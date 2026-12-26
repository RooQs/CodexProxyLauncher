use super::*;
use std::{net::{TcpListener,TcpStream,Shutdown},os::fd::AsRawFd,io::{Read,Write},sync::{Arc,Mutex,atomic::{AtomicUsize,Ordering}},thread,time::Duration};
extern "C" {
    fn initRelay()->i32;
    fn tunnel(fd:i32,url:*const c_char,proxy:*const c_char,user:*const c_char,pass:*const c_char);
    fn probe(url:*const c_char,proxy:*const c_char,user:*const c_char,pass:*const c_char,timeout:i32)->i32;
}
pub struct Login { proxy:CString,user:CString,pass:CString }
impl Login {
    #[cfg(test)]
    pub fn test_login(item:&Item,pass:&str)->Arc<Self>{
        Arc::new(Self{proxy:c(&item.url.replacen("socks5://","socks5h://",1)),user:c(&item.user),pass:c(pass)})
    }
    pub fn load(item:&Item)->ResultT<Arc<Self>>{
        let pass=if item.user.is_empty(){c("")}else{
            let raw=unsafe{readPass(c(&item.key()).as_ptr())};
            if raw.is_null(){return Err("钥匙串读取失败，请重新保存密码".into())}
            unsafe{let v=CStr::from_ptr(raw).to_owned();releaseEntry(raw);v}
        };
        Ok(Arc::new(Self{proxy:c(&item.url.replacen("socks5://","socks5h://",1)),user:c(&item.user),pass}))
    }
    pub fn direct()->Arc<Self>{Arc::new(Self{proxy:c(""),user:c(""),pass:c("")})}
    pub fn test(&self,timeout:i32)->String{
        let now=std::time::Instant::now();
        let mut results=Vec::new();
        for (name,url) in [("API","https://api.openai.com/"),("ChatGPT","https://chatgpt.com/")]{
            let code=unsafe{probe(c(url).as_ptr(),self.proxy.as_ptr(),self.user.as_ptr(),self.pass.as_ptr(),timeout)};
            let error=match code{0=>continue,407|67=>"认证失败",5|6=>"DNS 失败",7=>"连接失败",28=>"连接超时",35|60=>"TLS 失败",97=>"SOCKS 握手失败",_=>"连接异常"};
            results.push(format!("{name} {error} ({code})"));
        }
        if results.is_empty(){format!("{} ms",now.elapsed().as_millis())}else{results.join(" · ")}
    }
}
fn serve(mut socket:TcpStream,login:Option<Arc<Login>>,rules:Arc<bypass::Rules>)->std::io::Result<()>{
    socket.set_read_timeout(Some(Duration::from_secs(10)))?;
    socket.set_write_timeout(Some(Duration::from_secs(30)))?;
    let Some(auth)=login else{return socket.write_all(b"HTTP/1.1 503 Service Unavailable\r\nConnection: close\r\n\r\n")};
    let mut header=Vec::new();
    let mut byte=[0];
    while !header.ends_with(b"\r\n\r\n"){
        if header.len()>=16384{return Ok(())}
        socket.read_exact(&mut byte)?;
        header.push(byte[0]);
    }
    let line=String::from_utf8_lossy(&header);
    let mut words=line.split_whitespace();
    if words.next()!=Some("CONNECT"){
        return socket.write_all(b"HTTP/1.1 405 Method Not Allowed\r\nConnection: close\r\n\r\n")
    }
    let target=words.next().unwrap_or("");
    if target.contains('/') || target.contains('@') || !target.contains(':'){return Ok(())}
    let Ok(url)=proxy(target) else{return Ok(())};
    let auth=if rules.matches(target){Login::direct()}else{auth};
    socket.set_read_timeout(None)?;
    unsafe{tunnel(socket.as_raw_fd(),c(&url).as_ptr(),auth.proxy.as_ptr(),auth.user.as_ptr(),auth.pass.as_ptr())}
    Ok(())
}
type Connections=Arc<Mutex<std::collections::HashMap<usize,TcpStream>>>;
#[derive(Default)]
pub struct Hub{
    pub bypass:Arc<Mutex<Arc<bypass::Rules>>>,
    pub route:Arc<Mutex<Option<Arc<Login>>>>,
    connections:Connections,
    pub total:Arc<AtomicUsize>,
    pub port:u16,
    generation:Arc<AtomicUsize>
}
impl Hub {
    pub fn bind(&mut self,port:u16)->ResultT<()>{
        if self.port==port && port!=0{return Ok(())}
        let listener=TcpListener::bind(("127.0.0.1",port)).map_err(|e|format!("端口 {port} 无法使用：{e}"))?;
        listener.set_nonblocking(true).map_err(|e|e.to_string())?;
        self.port=listener.local_addr().unwrap().port();
        let current=self.generation.clone();
        let id=current.fetch_add(1,Ordering::SeqCst)+1;
        let route=self.route.clone();
        let bypass=self.bypass.clone();
        let total=self.total.clone();
        let sockets=self.connections.clone();
        thread::spawn(move||{
            while current.load(Ordering::SeqCst)==id{
                let Ok((conn,_))=listener.accept() else{thread::sleep(Duration::from_millis(45));continue};
                let mut guard=sockets.lock().unwrap();
                if guard.len()>=128{continue}
                let Ok(copy)=conn.try_clone() else{continue};
                let n=total.fetch_add(1,Ordering::Relaxed);
                guard.insert(n,copy);
                let login=route.lock().unwrap().clone();
                let rules=bypass.lock().unwrap().clone();
                drop(guard);
                let map=sockets.clone();
                thread::spawn(move||{
                    let _=serve(conn,login,rules);
                    map.lock().unwrap().remove(&n);
                });
            }
        });
        Ok(())
    }
    pub fn count(&self)->usize{self.connections.lock().unwrap().len()}
    pub fn close(&self){for stream in self.connections.lock().unwrap().values(){let _=stream.shutdown(Shutdown::Both);}}
}
pub fn initialize()->ResultT<()>{
    if unsafe{initRelay()}!=0{return Err("无法初始化网络服务".into())}
    Ok(())
}
