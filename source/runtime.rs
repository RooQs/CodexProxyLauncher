use super::*;
use std::{io::{Read,Write},os::unix::{net::UnixListener,fs::{OpenOptionsExt,PermissionsExt}},sync::{Arc,Mutex,atomic::Ordering,mpsc},time::{Duration,Instant,SystemTime,UNIX_EPOCH},thread,collections::HashMap};
extern "C" {
    fn beginMenu();
    fn editBypass(flags:*mut u8,custom:*const c_char,error:*const c_char)->*mut c_char;
    fn counter(which:i32)->u64;
    fn tick()->i32;
    fn renderMenu(name:*const c_char,status:*const c_char,details:*const c_char,rows:*const c_char,index:i32,state:i32,clients:*const c_char,stats:*const c_char);
    fn desktopPaths()->*mut c_char;
    fn prefString(key:*const c_char)->*mut c_char;
    fn pref(key:*const c_char)->i32;
    fn setPref(key:*const c_char,n:i32);
    fn trusted(path:*const c_char)->i32;
}
fn take(ptr:*mut c_char)->String{unsafe{
    if ptr.is_null(){return String::new()}
    let v=CStr::from_ptr(ptr).to_string_lossy().into_owned();releaseEntry(ptr);v
}}
fn get(key:&str)->i32{unsafe{pref(c(key).as_ptr())}}
fn set(key:&str,n:i32){unsafe{setPref(c(key).as_ptr(),n)}}
fn log(dir:&Path,msg:&str){
    let path=dir.join("events.log");
    if path.metadata().is_ok_and(|m|m.len()>128_000){let _=fs::rename(&path,dir.join("events.previous.log"));}
    if let Ok(mut f)=fs::OpenOptions::new().mode(0o600).create(true).append(true).open(path){
        let time=SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
        let _=writeln!(f,"{time} {msg}");
    }
}
fn discover()->(String,String,String){
    let paths=take(unsafe{desktopPaths()});
    let apps:Vec<_>=paths.lines().map(str::to_string).collect();
    let manual=take(unsafe{prefString(c("cliPath").as_ptr())});
    let mut cli=String::new();
    let mut rows=vec![];
    for path in shared::cli_candidates(&apps,&manual){
        let p=path.to_string_lossy().into_owned();
        let signed=unsafe{trusted(c(&p).as_ptr())!=0};
        let version=if signed{
            Command::new(&path).arg("--version").stdin(std::process::Stdio::null()).output().ok()
                .and_then(|o|String::from_utf8(o.stdout).ok()).and_then(|s|s.strip_prefix("codex-cli ").map(|v|v.trim().to_owned()))
        }else{None};
        let source=if p.contains(".app/"){"桌面内置".to_owned()}else if p.starts_with("/opt/homebrew/"){"Homebrew".to_owned()}else{path.parent().unwrap().display().to_string()};
        let ver=version.as_deref().unwrap_or(if p==manual{"手动选择"}else{"点击确认使用"});
        let row=format!("{p}\t{source}  ·  {ver}");
        if cli.is_empty() && (version.is_some() || manual==p){
            cli=p;rows.insert(0,row)
        }else{rows.push(row)}
    }
    (apps.first().cloned().unwrap_or_default(),cli,rows.join("\n"))
}
fn control(dir:&Path,reply:Arc<Mutex<String>>)->ResultT<PathBuf>{
    let path=dir.join("control.sock");
    if path.exists(){fs::remove_file(&path).map_err(|e|e.to_string())?}
    let server=UnixListener::bind(&path).map_err(|e|e.to_string())?;
    fs::set_permissions(&path,fs::Permissions::from_mode(0o600)).map_err(|e|e.to_string())?;
    thread::spawn(move||{
        for mut s in server.incoming().flatten(){
            let _=s.set_read_timeout(Some(Duration::from_secs(1)));
            let mut msg=[0;7];
            if s.read_exact(&mut msg).is_ok()&& &msg==b"launch\n"{
                let _=s.write_all(reply.lock().unwrap().as_bytes());
            }
        }
    });
    Ok(path)
}
fn title(p:&Item)->&str{if p.name.is_empty(){&p.url}else{&p.name}}
fn endpoint(p:&Item,port:u16)->ResultT<Arc<relay::Login>>{
    let addr=p.url.split_once("://").unwrap().1;
    if ["localhost","127.0.0.1","[::1]"].iter().any(|h|addr.eq_ignore_ascii_case(&format!("{h}:{port}"))){
        return Err("上游代理不能指向本地监听端口".into())
    }
    relay::Login::load(p)
}
fn verify_desktop(path:&str)->ResultT<()>{
    if path.is_empty()||!Path::new(path).exists(){return Err("未检测到桌面端，请在「客户端」中选择应用。".into())}
    if unsafe{running()}!=0{return Err("桌面端已在运行。请按 ⌘Q 完全退出后再启动，现有会话不会被强制关闭。".into())}
    if unsafe{trusted(c(path).as_ptr())}==0{return Err("无法验证 OpenAI 桌面应用的签名。".into())}
    Ok(())
}
fn launch(path:&str,hub:&relay::Hub)->ResultT<()>{
    verify_desktop(path)?;
    if hub.port==0 || hub.route.lock().unwrap().is_none(){return Err("请先配置可用的代理或明确关闭代理以直连。".into())}
    let rules=hub.bypass.lock().unwrap().clone();
    let out=Command::new("/usr/bin/open").arg("-a").arg(path).args(desktop_args(&format!("http://127.0.0.1:{}",hub.port),&rules)).output().map_err(|e|e.to_string())?;
    if out.status.success(){Ok(())}else{Err(String::from_utf8_lossy(&out.stderr).into_owned())}
}
fn update(hub:&relay::Hub,list:&List,reply:&Mutex<String>,cli:&str)->String{
    let result=if get("direct")!=0{Ok(relay::Login::direct())}
        else{list.items.get(list.selected).ok_or_else(||"尚未配置代理".to_owned()).and_then(|p|endpoint(p,hub.port))};
    let error=result.as_ref().err().cloned().unwrap_or_default();
    *hub.route.lock().unwrap()=result.ok();
    if get("immediate")!=0{hub.close()}
    *reply.lock().unwrap()=if hub.port==0{"本地代理端口不可用，请在偏好设置中更改。".into()}
        else if !error.is_empty(){error.clone()}
        else if cli.is_empty(){"未找到已确认的 Codex CLI，请在菜单栏的「客户端」中选择。".into()}
        else{format!("{}\t{}",hub.port,cli)};
    error
}
fn edit_bypass(dir:&Path,hub:&relay::Hub,config:&mut bypass::Config){
    let mut next=config.clone();
    let mut error=String::new();
    loop{
        let ptr=unsafe{editBypass(&mut next.flags,c(&next.custom).as_ptr(),c(&error).as_ptr())};
        if ptr.is_null(){return}
        next.custom=take(ptr);
        match next.compile(){
            Ok(rules)=>{
                if let Err(e)=next.save(dir){alert(&e);return}
                *hub.bypass.lock().unwrap()=Arc::new(rules);
                *config=next;
                log(dir,"bypass rules updated");
                return
            }
            Err(e)=>error=e,
        }
    }
}
pub fn run()->ResultT<()>{
    let dir=shared::dir();
    fs::create_dir_all(&dir).map_err(|e|e.to_string())?;
    let lock=fs::OpenOptions::new().create(true).write(true).truncate(false).mode(0o600).open(dir.join("manager.lock")).map_err(|e|e.to_string())?;
    if lock.try_lock().is_err(){return Ok(())}
    let mut list=List::load(&dir)?;
    unsafe{beginMenu()};
    relay::initialize()?;
    let mut hub=relay::Hub::default();
    let mut config=bypass::Config::load(&dir)?;
    *hub.bypass.lock().unwrap()=Arc::new(config.compile()?);
    let mut bind_error=hub.bind(get("port") as u16).err().unwrap_or_default();
    let mut clients=discover();
    let reply=Arc::new(Mutex::new(String::new()));
    let mut issue=update(&hub,&list,&reply,&clients.1);
    let sock=control(&dir,reply.clone())?;
    let (tx,rx)=mpsc::channel::<(usize,String,String)>();
    let mut results=HashMap::<String,String>::new();
    let mut generation=0usize;
    let mut next=Instant::now();
    let mut repaint=Instant::now();
    let mut check=if get("noAuto")==0{1}else{0};
    let mut last=String::new();
    let mut dirty=true;
    log(&dir,"manager started");
    loop{
        let action=if dirty{0}else{unsafe{tick()}};
        let mut reset=false;
        if action!=0{dirty=true}
        match action{
            1=>{set("direct",1-get("direct"));reset=true;}
            2|8=>{
                let prev=list.clone();
                if let Err(e)=list.manage(&dir,action==8){alert(&e);list=prev;}
                else if list!=prev{reset=true;}
            }
            3=>{
                if clients.0.is_empty()||!Path::new(&clients.0).exists(){clients=discover()}
                if let Err(e)=launch(&clients.0,&hub){alert(&e)}
            }
            4=>check=1,
            5=>check=2,
            6=>{clients=discover();reset=true;}
            7=>{
                let info=fs::read_to_string(dir.join("events.log")).unwrap_or_default();
                let recent=info.lines().rev().take(5).map(|s|s.split_once(' ').map(|v|v.1).unwrap_or(s)).collect::<Vec<_>>().join("\n");
                alert(&format!("桌面端   {}\nCLI   {}\n本地 CONNECT 代理   127.0.0.1:{}\n当前连接 {}   ·   累计接入 {}\n上行 {:.1} KiB    下行 {:.1} KiB   失败 {}\n\n最近记录\n{}\n\n检测仅验证两个站点的 TLS 连接，不代表账号或额度状态。",clients.0,clients.1,hub.port,hub.count(),hub.total.load(Ordering::Relaxed),unsafe{counter(0)} as f64/1024.,unsafe{counter(1)} as f64/1024.,unsafe{counter(2)},recent));
            }
            30=>{
                if let Err(e)=hub.bind(get("port") as u16){
                    if hub.port!=0{set("port",hub.port as i32)}else{bind_error=e.clone()}
                    alert(&e)
                }else{bind_error.clear();reset=true;}
            }
            31|32|36=>next=Instant::now(),
            39=>break,
            41=>edit_bypass(&dir,&hub,&mut config),
            i if i>=100 && ((i-100) as usize)<list.items.len()=>{
                let prev=list.selected;
                list.selected=(i-100) as usize;
                if let Err(e)=list.save(&dir){list.selected=prev;alert(&e)}
                else{set("direct",0);reset=true;}
            }
            _=>{}
        }
        if reset{
            issue=update(&hub,&list,&reply,&clients.1);
            generation+=1;
            results.clear();last.clear();
            check=if get("noAuto")==0{1}else{0};
            log(&dir,if get("direct")!=0{"direct mode"}else{"proxy settings updated"});
        }
        let direct=get("direct")!=0;
        let selected=list.items.get(list.selected);
        if (check>0 || (get("noAuto")==0 && Instant::now()>=next)) && (!direct||check==2){
            let timeout=get("timeout");
            for (i,p) in list.items.iter().enumerate(){
                if check!=2 && i!=list.selected{continue}
                let key=p.key();
                if results.get(&key).is_some_and(|v|v=="检测中"){continue}
                let login=if i==list.selected&&!direct{hub.route.lock().unwrap().clone().ok_or_else(||issue.clone())}else{endpoint(p,hub.port)};
                match login{
                    Ok(login)=>{
                        let tx=tx.clone();results.insert(key.clone(),"检测中".into());
                        thread::spawn(move||{let _=tx.send((generation,key,login.test(timeout)));});
                    }
                    Err(e)=>{results.insert(key,e);}
                }
            }
            check=0;dirty=true;next=Instant::now()+Duration::from_secs(get("interval").max(10) as u64);
        }
        while let Ok((g,key,result))=rx.try_recv(){
            if g!=generation{continue}
            if selected.is_some_and(|p|p.key()==key){last=local_time();}
            log(&dir,&format!("TLS check: {result}"));
            results.insert(key,result);dirty=true;
        }
        if Instant::now()>=repaint && !clients.1.is_empty() && !Path::new(&clients.1).is_file(){
            clients=discover();
            issue=update(&hub,&list,&reply,&clients.1);
        }
        if dirty || Instant::now()>=repaint{
            let name=if direct{"直接连接"}else{selected.map(title).unwrap_or("CodexProxyLauncher")};
            let (state,status)=if !bind_error.is_empty(){(3,bind_error.as_str())}
                else if direct{(0,"上游代理已关闭 · 新连接直连")}
                else if !issue.is_empty(){(if selected.is_none(){0}else{3},issue.as_str())}
                else if let Some(s)=selected.and_then(|p|results.get(&p.key())){
                    (if s=="检测中"{1}else if s.ends_with(" ms"){2}else{3},s.as_str())
                }else{(0,"尚未检测")};
            let rows=list.items.iter().map(|p|format!("{}    {}\t{}",title(p),results.get(&p.key()).map(String::as_str).unwrap_or(""),p.url)).collect::<Vec<_>>().join("\n");
            let details=format!("127.0.0.1:{}   {}",hub.port,if last.is_empty(){String::new()}else{format!("·   上次检测 {last}")});
            let stats=format!("{} 个连接   ·   累计接入 {}",hub.count(),hub.total.load(Ordering::Relaxed));
            unsafe{renderMenu(c(name).as_ptr(),c(status).as_ptr(),c(&details).as_ptr(),c(&rows).as_ptr(),list.selected as i32,state,c(&clients.2).as_ptr(),c(&stats).as_ptr())}
            repaint=Instant::now()+Duration::from_secs(4);dirty=false;
        }
    }
    hub.close();let _=fs::remove_file(sock);
    log(&dir,"manager exited");
    Ok(())
}
fn local_time()->String{
    extern "C"{fn timeLabel()->*mut c_char;}
    take(unsafe{timeLabel()})
}
