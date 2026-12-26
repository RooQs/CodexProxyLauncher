mod bypass;
mod runtime;
mod shared;
mod relay;
#[cfg(test)] use std::env;
use std::{fs,net::Ipv6Addr,path::PathBuf,process::Command};
type ResultT<T> = Result<T,String>;

fn proxy(input:&str)->ResultT<String>{
    let s=input.trim();
    let (scheme,s)=s.split_once("://").unwrap_or(("http",s));
    if !matches!(scheme,"http"|"https"|"socks5"){return Err("请选择 HTTP、HTTPS 或 SOCKS5。".into())}
    let s=s.strip_suffix('/').unwrap_or(s);
    let err="地址请填写 IP 或主机名，端口请填写数字。";
    let (host,port)=s.rsplit_once(':').ok_or(err)?;
    let valid=if host.starts_with('[')&&host.ends_with(']'){
        host[1..host.len()-1].parse::<Ipv6Addr>().is_ok()
    }else{
        host.len()<=253 && host.split('.').all(|p| !p.is_empty() && p.len()<=63 && !p.starts_with('-') && !p.ends_with('-') && p.bytes().all(|c|c.is_ascii_alphanumeric()||c==b'-'))
    };
    if !valid || !port.bytes().all(|c|c.is_ascii_digit()){return Err(err.into())}
    let n=port.parse::<u16>().ok().filter(|&n|n>0).ok_or("端口范围为 1 到 65535。")?;
    Ok(format!("{scheme}://{host}:{n}"))
}
#[cfg(test)]
fn args(p:&str)->Vec<String>{desktop_args(p,&bypass::Config::default().compile().unwrap())}
fn desktop_args(p:&str,rules:&bypass::Rules)->Vec<String>{
    let no_proxy=rules.environment();
    let mut v=vec![];
    for key in shared::KEYS{
        let value=shared::value(key,p,&no_proxy);
        v.extend(["--env".into(),format!("{key}={value}")]);
    }
    v.extend(["--args".into(),format!("--proxy-server={p}"),format!("--proxy-bypass-list={}",rules.desktop())]);
    v
}
use std::ffi::{c_char,CString,CStr};
use std::path::Path;
extern "C" {
    fn storePass(key:*const c_char,pass:*const c_char)->i32;
    fn readPass(key:*const c_char)->*mut c_char;
    fn forgetPass(key:*const c_char)->i32;
    fn running() -> i32;
    fn notice(message:*const c_char);
    fn confirm(label:*const c_char) -> i32;
    fn settings(rows:*const c_char, index:*mut i32, error:*const c_char, draft:*const c_char) -> *mut c_char;
    fn releaseEntry(s:*mut c_char);
}
fn c(s:&str)->CString { CString::new(s.replace('\0',"")).unwrap() }
fn alert(s:&str){ unsafe {notice(c(s).as_ptr())} }

#[derive(Clone,Default,Debug,PartialEq)]
struct Item { name:String, url:String, user:String }
impl Item {
    fn key(&self)->String{format!("{}|{}",self.url,self.user)}
    fn parse(line:&str)->ResultT<Self>{
        let (name,address)=line.split_once('\t').unwrap_or(("",line));
        let (address,user)=address.split_once('\t').unwrap_or((address,""));
        if user.chars().any(char::is_control){return Err("账号中不能有控制字符。".into())}
        let name=name.trim();
        if name.chars().any(char::is_control) || name.chars().count()>50 {
            return Err("名称最多 50 个字，不能包含控制字符。".into())
        }
        Ok(Self{name:name.into(),url:proxy(address)?,user:user.into()})
    }
    fn label(&self)->String {
        if self.name.is_empty(){ self.url.clone() }
        else {format!("{}     {}",self.name,self.url)}
    }
}
#[derive(Default,Debug,PartialEq,Clone)]
struct List { items:Vec<Item>, selected:usize }
impl List {
    fn load(dir:&Path)->ResultT<Self>{
        let path=dir.join("proxies.tsv");
        if !path.try_exists().map_err(|e|e.to_string())? {
            let legacy=dir.join("http-proxy.txt");
            if !legacy.try_exists().map_err(|e|e.to_string())? {return Ok(Self::default())}
            let old=fs::read_to_string(legacy).map_err(|e|e.to_string())?;
            return Ok(Self{items:vec![Item::parse(old.trim())?],selected:0})
        }
        let data=fs::read_to_string(path).map_err(|e|e.to_string())?;
        let mut lines=data.lines();
        let selected=lines.next().and_then(|s|s.parse().ok()).unwrap_or(0);
        let items=lines.map(Item::parse).collect::<ResultT<Vec<_>>>()?;
        Ok(Self{selected:selected.min(items.len().saturating_sub(1)),items})
    }
    fn save(&self,dir:&Path)->ResultT<()>{
        let mut data=format!("{}\n",self.selected);
        for p in &self.items { data.push_str(&format!("{}\t{}\t{}\n",p.name,p.url,p.user)); }
        let tmp=dir.join(format!("{}.tmp",std::process::id()));
        fs::create_dir_all(dir).and_then(|_|fs::write(&tmp,data))
            .and_then(|_|fs::rename(tmp,dir.join("proxies.tsv")))
            .map_err(|e|format!("保存代理列表失败：{e}"))
    }
    fn put(&mut self,item:Item,edit:bool)->ResultT<()>{
        if self.items.iter().enumerate().any(|(i,p)|(!edit||i!=self.selected)&&p.name==item.name){
            return Err("代理名称已存在，请换一个名称。".into())
        }
        if self.items.iter().enumerate().any(|(i,p)|(!edit || i!=self.selected) && p.user==item.user && p.url.eq_ignore_ascii_case(&item.url)){
            return Err("此代理地址已在列表中，请直接选择或编辑。".into())
        }
        if edit {self.items[self.selected]=item}
        else {self.selected=self.items.len();self.items.push(item)}
        Ok(())
    }
    fn remove(&mut self){
        self.items.remove(self.selected);
        self.selected=self.selected.min(self.items.len().saturating_sub(1));
    }
    fn rows(&self)->CString {
        c(&self.items.iter().map(|p|format!("{}\t{}\t{}",p.name,p.url,p.user)).collect::<Vec<_>>().join("\n"))
    }
    fn change(&mut self, text:&str, index:usize)->ResultT<()> {
        let fields:Vec<_>=text.split('\t').map(str::trim).collect();
        let [name,scheme,host,port,user]=fields[..] else {return Err("请检查输入，不能包含制表符。".into())};
        if name.is_empty(){return Err("请输入代理名称。".into())}
        if port.is_empty() || !port.bytes().all(|b|b.is_ascii_digit()){return Err("请输入 1 到 65535 的端口号。".into())}
        let host=if host.parse::<Ipv6Addr>().is_ok(){format!("[{host}]")}else{host.to_owned()};
        if user.contains(':') && scheme!="socks5"{return Err("HTTP 代理账号不能包含冒号。".into())}
        if scheme=="socks5" && user.len()>255{return Err("SOCKS5 账号不得超过 255 字节。".into())}
        let item=Item::parse(&format!("{name}\t{scheme}://{host}:{port}\t{user}"))?;
        let edit=index<self.items.len();
        let prev=self.selected;
        if edit { self.selected=index; }
        let result=self.put(item,edit);
        if result.is_err(){ self.selected=prev; }
        result
    }
    fn update_login(&mut self,text:&str,i:usize,password:&str)->ResultT<()> {
        let old=self.items.get(i).cloned();
        let mut copy=List{items:self.items.clone(),selected:self.selected};
        copy.change(text,i)?;
        let item=&copy.items[copy.selected];
        if item.user.is_empty(){
            if !password.is_empty(){return Err("使用密码时请填写账号。".into())}
        }else if password.is_empty(){
            if !old.is_some_and(|p|p.key()==item.key()){
                return Err("新账号或服务器变更后，请重新输入密码。".into())
            }
        }else{
            if item.url.starts_with("socks5:") && password.len()>255{return Err("SOCKS5 密码不得超过 255 字节。".into())}
            let status=unsafe{storePass(c(&item.key()).as_ptr(),c(password).as_ptr())};
            if status!=0{return Err(format!("钥匙串保存失败（{status}），请检查授权。"))}
        }
        *self=copy;
        Ok(())
    }
    fn manage(&mut self,dir:&Path,add:bool)->ResultT<()> {
        let mut index=if add{self.items.len()}else{self.selected} as i32;
        let mut draft=String::new();
        let mut error=String::new();
        loop {
            let text=unsafe {
                let ptr=settings(self.rows().as_ptr(),&mut index,c(&error).as_ptr(),c(&draft).as_ptr());
                if ptr.is_null(){return Ok(())}
                let s=CStr::from_ptr(ptr).to_string_lossy().into_owned();
                releaseEntry(ptr);
                s
            };
            let i=index as usize;
            let previous=self.items.get(i).cloned();
            if text=="delete" && i<self.items.len(){
                if unsafe{confirm(c(&self.items[i].label()).as_ptr())}==0 {continue}
                self.selected=i;
                self.remove();
            } else {
                let mut parts=text.splitn(6,'\t');
                draft=parts.by_ref().take(5).collect::<Vec<_>>().join("\t");
                let password=parts.next().unwrap_or("");
                if let Err(e)=self.update_login(&draft,i,password){
                    error=e;
                    continue
                }
            }
            self.save(dir)?;
            if let Some(old)=previous.filter(|p|!p.user.is_empty()){
                if !self.items.iter().any(|p|p.key()==old.key()) && unsafe{forgetPass(c(&old.key()).as_ptr())}!=0{
                    alert("配置已保存，但旧密码未能从钥匙串删除。")
                }
            }
            return Ok(())
        }
    }
}
fn main(){if let Err(e)=runtime::run(){alert(&e)}}
#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn normal(){
        for h in ["127.0.0.1","proxy.example.com","[::1]"]{
            assert_eq!(proxy(&format!(" {h}:8080/ ")).unwrap(),format!("http://{h}:8080"));
        }
        assert_eq!(proxy("http://localhost:80").unwrap(),"http://localhost:80");
    }
    #[test] fn invalid(){
        for s in ["","a:0","x:65536","ftp://a:80","http://user:pass@host:1234","x:80/path","a b:1","x:1;echo","socks://x:1",":8080","--foo:1"]{assert!(proxy(s).is_err(),"{s}")}
    }
    #[test] fn scoped(){
        let before=env::var_os("HTTP_PROXY");
        let a=args("http://localhost:8811");
        assert!(a.contains(&"HTTPS_PROXY=http://localhost:8811".into()));
        assert!(a.contains(&"--proxy-server=http://localhost:8811".into()));
        assert_eq!(before,env::var_os("HTTP_PROXY"));
    }
    #[test] fn protocols(){
        let mut l=List::default();
        for scheme in ["http","https","socks5"]{
            l.change(&format!("测试{scheme}\t{scheme}\t::1\t1080\t"),l.items.len()).unwrap();
            let url=&l.items[l.selected].url;
            assert_eq!(*url,format!("{scheme}://[::1]:1080"));
            assert!(args(url).contains(&format!("--proxy-server={url}")));
            assert!(args(url).contains(&format!("HTTPS_PROXY={url}")));
        }
        assert!(l.change("a\thttp\tx\t0\t",0).is_err());
        assert!(l.change("a\thttp\tx:81\t90\t",0).is_err());
        assert!(l.change("a\thttp\t::1\t1080\t",1).is_err());
        assert_eq!(l.selected,2);
    }
    #[test] fn authentication(){
        let mut l=List::default();
        assert!(l.update_login("test\thttp\tproxy.example\t8080\tuser",0,"").is_err());
        assert!(l.update_login("test\thttp\tproxy.example\t8080\t",0,"invalid").is_err());
        l.change("test\thttp\tproxy.example\t8080\tuser",0).unwrap();
        assert!(l.update_login("new\thttp\tproxy.example\t8080\tuser",0,"").is_ok());
        assert!(l.update_login("new\thttp\tother.example\t8080\tuser",0,"").is_err());
        assert!(l.update_login("new\thttp\tproxy.example\t8080\t",0,"").is_ok());
    }
    #[test] fn profiles(){
        let dir=env::temp_dir().join(format!("codex-list-test-{}",std::process::id()));
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("http-proxy.txt"),"localhost:8888").unwrap();
        let mut list=List::load(&dir).unwrap();
        assert_eq!(list.items.len(),1);
        let p=Item::parse("办公室\tproxy.local:1234").unwrap();
        list.put(p.clone(),false).unwrap();
        assert!(list.put(p,false).is_err());
        assert_eq!(list.selected,1);
        list.put(Item::parse("家\t127.0.0.1:8080").unwrap(),true).unwrap();
        list.save(&dir).unwrap();
        assert_eq!(List::load(&dir).unwrap(),list);
        list.remove();
        assert_eq!(list.selected,0);
        list.remove();
        list.save(&dir).unwrap();
        assert!(List::load(&dir).unwrap().items.is_empty());
        fs::remove_dir_all(dir).unwrap();
    }
}

#[cfg(test)] #[path="tests.rs"] mod local_checks;
