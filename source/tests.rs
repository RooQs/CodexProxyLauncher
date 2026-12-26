use super::*;
#[test]
#[ignore]
fn test_keychain_roundtrip(){
    let key=c(&format!("test-only-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    let value=c("demo@:#% password");
    unsafe{
        assert_eq!(storePass(key.as_ptr(),value.as_ptr()),0);
        let raw=readPass(key.as_ptr());
        let deleted=forgetPass(key.as_ptr());
        assert_eq!(deleted,0);
        assert!(!raw.is_null());
        assert_eq!(CStr::from_ptr(raw),value.as_c_str());
        releaseEntry(raw);
        assert!(readPass(key.as_ptr()).is_null());
    }
}
#[test]
#[ignore]
fn local_relay(){
    use std::{net::{TcpListener,TcpStream},io::{Read,Write},time::Duration};
    fn header(sock:&mut TcpStream)->String{
        let mut data=vec![];
        while !data.ends_with(b"\r\n\r\n"){
            let mut b=[0];sock.read_exact(&mut b).unwrap();data.push(b[0]);
        }
        String::from_utf8(data).unwrap()
    }
    relay::initialize().unwrap();
    let mut hub=relay::Hub::default();
    hub.bind(0).unwrap();
    let addr=format!("127.0.0.1:{}",hub.port);
    for kind in ["http","socks5"]{
        let server=TcpListener::bind("127.0.0.1:0").unwrap();
        let item=Item{name:"Demo".into(),url:format!("{kind}://{}",server.local_addr().unwrap()),user:"demo".into()};
        *hub.route.lock().unwrap()=Some(relay::Login::test_login(&item,"a@b:c"));
        let worker=std::thread::spawn(move||{
            let (mut s,_)=server.accept().unwrap();
            s.set_read_timeout(Some(Duration::from_secs(4))).unwrap();
            if kind=="http"{
                let msg=header(&mut s);
                assert!(msg.contains("Proxy-Authorization: Basic ZGVtbzphQGI6Yw=="));
                s.write_all(b"HTTP/1.1 200 OK\r\n\r\n").unwrap();
            }else{
                let mut prefix=[0;2];s.read_exact(&mut prefix).unwrap();
                s.read_exact(&mut vec![0;prefix[1] as usize]).unwrap();
                s.write_all(&[5,2]).unwrap();
                let mut login=[0;12];s.read_exact(&mut login).unwrap();
                assert_eq!(&login,b"\x01\x04demo\x05a@b:c");
                s.write_all(&[1,0]).unwrap();
                let mut req=[0;5];s.read_exact(&mut req).unwrap();
                assert_eq!(req[3],3);
                s.read_exact(&mut vec![0;req[4] as usize+2]).unwrap();
                s.write_all(&[5,0,0,1,127,0,0,1,12,34]).unwrap();
            }
            let mut buf=[0;4];s.read_exact(&mut buf).unwrap();assert_eq!(&buf,b"ping");
            s.write_all(b"pong").unwrap();
        });
        let mut client=TcpStream::connect(addr.trim_start_matches("http://")).unwrap();
        client.set_read_timeout(Some(Duration::from_secs(6))).unwrap();
        client.write_all(b"CONNECT example.test:443 HTTP/1.1\r\nHost: example.test:443\r\n\r\n").unwrap();
        assert!(header(&mut client).contains("200"));
        *hub.route.lock().unwrap()=None;
        client.write_all(b"ping").unwrap();
        let mut response=[0;4];client.read_exact(&mut response).unwrap();
        assert_eq!(&response,b"pong");worker.join().unwrap();
    }
}

#[test]
#[ignore]
fn relay_applies_bypass_to_new_tunnels(){
    use std::{net::{TcpStream,TcpListener},sync::Arc,io::{Write,Read},time::Duration};
    relay::initialize().unwrap();
    let mut hub=relay::Hub::default();
    hub.bind(0).unwrap();
    let dest=TcpListener::bind("127.0.0.1:0").unwrap();
    let upstream=TcpListener::bind("127.0.0.1:0").unwrap();
    let target=dest.local_addr().unwrap();
    let item=Item{name:"test".into(),url:format!("http://{}",upstream.local_addr().unwrap()),user:String::new()};
    *hub.route.lock().unwrap()=Some(relay::Login::load(&item).unwrap());
    let request=format!("CONNECT {target} HTTP/1.1\r\nHost: {target}\r\n\r\n");
    let dial=||{
        let mut s=TcpStream::connect(("127.0.0.1",hub.port)).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        s.write_all(request.as_bytes()).unwrap();
        s
    };
    let accept=|listener:&TcpListener|{
        listener.set_nonblocking(true).unwrap();
        for _ in 0..100 {
            if let Ok((s,_))=listener.accept(){
                s.set_nonblocking(false).unwrap();
                s.set_read_timeout(Some(Duration::from_secs(4))).unwrap();
                return s
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        panic!("No connection to {:?}",listener.local_addr())
    };
    let cfg=bypass::Config{flags:0,custom:target.to_string()};
    *hub.bypass.lock().unwrap()=Arc::new(cfg.compile().unwrap());
    let mut direct=dial();
    let mut peer=accept(&dest);
    let mut bytes=[0;128];
    assert!(direct.read(&mut bytes).unwrap()>0 && bytes.starts_with(b"HTTP/1.1 200"));
    *hub.bypass.lock().unwrap()=Arc::new(bypass::Rules::default());
    let _second=dial();
    let mut routed=accept(&upstream);
    let n=routed.read(&mut bytes).unwrap();
    assert!(bytes[..n].starts_with(format!("CONNECT {target}").as_bytes()));
    direct.write_all(b"keep").unwrap();
    peer.read_exact(&mut bytes[..4]).unwrap();
    assert_eq!(&bytes[..4],b"keep");
    hub.close();
}
