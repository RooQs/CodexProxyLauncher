mod shared;
mod bypass;
use std::{env,process::{Command,Stdio},os::unix::{net::UnixStream,process::CommandExt},io::{Read,Write},time::Duration,thread,path::PathBuf};
fn run()->Result<(),String>{
    if env::var_os("CPL_WRAPPER_PID").is_some_and(|n|n==std::process::id().to_string().as_str()){
        return Err("CLI 路径指向了包装器，请在客户端设置里选择真实的 codex。".into())
    }
    let args:Vec<_>=env::args_os().skip(1).collect();
    let socket=shared::dir().join("control.sock");
    let exe=env::current_exe().map_err(|e|e.to_string())?;
    let mut boot=false;
    let mut response=String::new();
    for _ in 0..150 {
        if let Ok(mut stream)=UnixStream::connect(&socket){
            stream.set_read_timeout(Some(Duration::from_secs(5))).map_err(|e|e.to_string())?;
            stream.write_all(b"launch\n").map_err(|e|e.to_string())?;
            stream.take(8192).read_to_string(&mut response).map_err(|e|e.to_string())?;
            break;
        }
        if !boot{
            let bundle=exe.ancestors().nth(3).ok_or("找不到应用包")?;
            let status=Command::new("/usr/bin/open").arg("-g").arg(bundle)
                .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().map_err(|e|e.to_string())?;
            if !status.success(){return Err("启动管理器失败。请保留完整的 .app 包。".into())}
            boot=true;
        }
        thread::sleep(Duration::from_millis(100));
    }
    let Some((port,path))=response.split_once('\t') else{
        return Err(if response.is_empty(){"管理器未就绪，请检查菜单栏或钥匙串授权。".into()}else{response})
    };
    let port=port.parse::<u16>().map_err(|_|"代理端口无效")?;
    let cli=PathBuf::from(path);
    if !shared::valid_cli(&cli){return Err("未找到可用的 Codex CLI，请在客户端设置中重新检测。".into())}
    let url=format!("http://127.0.0.1:{port}");
    let mut cmd=Command::new(&cli);
    let no_proxy=bypass::Config::load(&shared::dir())?.compile()?.environment();
    for key in shared::KEYS{cmd.env(key,shared::value(key,&url,&no_proxy));}
    if let Some(parent)=cli.parent(){
        let mut paths=vec![parent.to_path_buf()];
        paths.extend(env::split_paths(&env::var_os("PATH").unwrap_or_default()));
        if let Ok(path)=env::join_paths(paths){cmd.env("PATH",path);}
    }
    let err=cmd.env("CPL_WRAPPER_PID",std::process::id().to_string()).args(args).exec();
    Err(format!("启动 {} 失败：{err}",cli.display()))
}
fn main(){if let Err(e)=run(){eprintln!("CodexProxyLauncher: {e}");std::process::exit(1)}}
