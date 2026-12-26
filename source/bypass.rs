// Shared by the menu app and the CLI wrapper. Never resolve a hostname here:
// a DNS lookup would leak names that should be resolved by the upstream proxy.
use std::{env, fs, net::IpAddr, os::unix::fs::OpenOptionsExt, io::Write, path::Path};

const LOOPBACK: &str = "localhost,127.0.0.1,::1";
const PRIVATE: &str = "10.0.0.0/8,172.16.0.0/12,192.168.0.0/16,fc00::/7";
const FILE: &str = "bypass.conf";

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Host {
    Ip(IpAddr),
    Network(IpAddr, u8),
    Exact(String),
    Subdomains(String),
    Suffix(String),
    Any,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Rule {
    host: Host,
    port: Option<u16>,
}

fn ip(s: &str) -> Option<IpAddr> {
    s.strip_prefix('[').and_then(|v| v.strip_suffix(']')).unwrap_or(s).parse().ok()
}

fn parse_port(s: &str) -> Option<u16> {
    if !s.bytes().all(|b| b.is_ascii_digit()) { return None }
    s.parse::<u16>().ok().filter(|p| *p > 0)
}

impl Rule {
    fn parse(s: &str) -> Option<Self> {
        let s = s.to_ascii_lowercase();
        let (host, port) = if s.contains('/') || ip(&s).is_some() {
            (s.as_str(), None)
        } else if let Some((h, p)) = s.rsplit_once(':') {
            if h.contains(':') && !h.starts_with('[') { return None }
            (h, Some(parse_port(p)?))
        } else { (s.as_str(), None) };
        let host = host.strip_suffix('.').unwrap_or(host);
        let kind = if let Some((addr, width)) = host.split_once('/') {
            let addr = ip(addr)?;
            if !width.bytes().all(|b| b.is_ascii_digit()) { return None }
            let bits: u8 = width.parse().ok()?;
            if bits > if addr.is_ipv4() { 32 } else { 128 } { return None }
            Host::Network(addr, bits)
        } else if let Some(addr) = ip(host) {
            Host::Ip(addr)
        } else if s == "*" && port.is_none() {
            Host::Any
        } else {
            let bare = host.strip_prefix("*.").or_else(|| host.strip_prefix('.')).unwrap_or(host);
            if bare.len() > 253 || bare.bytes().all(|b| b.is_ascii_digit() || b == b'.')
                || !bare.split('.').all(|part| !part.is_empty() && part.len() <= 63 &&
                    !part.starts_with('-') && !part.ends_with('-') &&
                    part.bytes().all(|c| c.is_ascii_alphanumeric() || c==b'-' || c==b'_')) {
                return None;
            }
            if host.starts_with("*.") { Host::Subdomains(bare.into()) }
            else if host.starts_with('.') { Host::Suffix(bare.into()) }
            else { Host::Exact(bare.into()) }
        };
        Some(Self { host: kind, port })
    }

    fn matches(&self, host: &str, addr: Option<IpAddr>, port: u16) -> bool {
        if self.port.is_some_and(|p| p != port) { return false }
        let child = |s: &str| host.strip_suffix(s).is_some_and(|prefix| prefix.ends_with('.'));
        match &self.host {
            Host::Ip(a) => Some(*a) == addr,
            Host::Network(a, n) => match (a, addr) {
                (IpAddr::V4(a), Some(IpAddr::V4(b))) => (u32::from(*a)^u32::from(b)).leading_zeros() >= *n as u32,
                (IpAddr::V6(a), Some(IpAddr::V6(b))) => (u128::from(*a)^u128::from(b)).leading_zeros() >= *n as u32,
                _ => false,
            },
            Host::Exact(s) => s==host,
            Host::Subdomains(s) => child(s),
            Host::Suffix(s) => s==host || child(s),
            Host::Any => true,
        }
    }

    fn text(&self, desktop: bool) -> String {
        let h = match &self.host {
            Host::Ip(IpAddr::V6(a)) if desktop || self.port.is_some() => format!("[{a}]"),
            Host::Ip(a) => a.to_string(),
            Host::Network(a,bits) => format!("{a}/{bits}"),
            Host::Exact(s) => s.clone(),
            Host::Subdomains(s) => format!("*.{s}"),
            Host::Suffix(s) => format!(".{s}"),
            Host::Any => "*".into(),
        };
        if let Some(p) = self.port { format!("{h}:{p}") } else { h }
    }
}

#[derive(Clone, Debug)]
pub struct Config {
    pub flags: u8, // loopback, private networks, inherited environment
    pub custom: String,
}

impl Default for Config {
    fn default() -> Self { Self { flags: 1, custom: String::new() } }
}

fn entries(s:&str) -> impl Iterator<Item=&str> {
    s.split([',',';','\n','，','；']).map(str::trim).filter(|v| !v.is_empty())
}

impl Config {
    pub fn load(dir:&Path) -> Result<Self,String> {
        let data=match fs::read_to_string(dir.join(FILE)) {
            Ok(s)=>s,
            Err(e) if e.kind()==std::io::ErrorKind::NotFound=>return Ok(Self::default()),
            Err(e)=>return Err(e.to_string()),
        };
        let (flags,custom)=data.split_once('\n').ok_or("代理绕过配置格式错误")?;
        let flags=flags.parse::<u8>().ok().filter(|n|*n<8).ok_or("代理绕过开关无效")?;
        Ok(Self{flags,custom:custom.into()})
    }

    pub fn save(&self,dir:&Path)->Result<(),String>{
        let temp=dir.join(format!(".bypass-{}.tmp",std::process::id()));
        let result=(||->std::io::Result<()>{
            let mut f=fs::OpenOptions::new().create_new(true).write(true).mode(0o600).open(&temp)?;
            write!(f,"{}\n{}",self.flags,self.custom)?;
            f.sync_all()?;
            fs::rename(&temp,dir.join(FILE))
        })();
        if result.is_err(){let _=fs::remove_file(&temp);}
        result.map_err(|e|format!("无法保存绕过规则：{e}"))
    }

    pub fn compile(&self)->Result<Rules,String>{
        let upper=env::var("NO_PROXY").unwrap_or_default();
        let lower=env::var("no_proxy").unwrap_or_default();
        self.with_env(&upper,&lower)
    }

    fn with_env(&self, upper:&str, lower:&str)->Result<Rules,String>{
        let mut rules=Vec::new();
        let mut seen=std::collections::HashSet::new();
        for (flag,src) in [(1,LOOPBACK),(2,PRIVATE),(4,upper),(4,lower),(0,self.custom.as_str())] {
            if flag!=0 && self.flags & flag == 0 {continue}
            for (idx,entry) in entries(src).enumerate(){
                let Some(rule)=Rule::parse(entry) else {
                    if flag==4 {continue}
                    return Err(format!("第 {} 条规则无效。请填写域名、IP 或网段，端口范围为 1–65535。",idx+1));
                };
                if seen.insert(rule.clone()){rules.push(rule)}
            }
        }
        let rules=Rules(rules, self.flags & 1 != 0);
        if rules.desktop().len()>32768{return Err("绕过列表过长，请精简后再保存。".into())}
        Ok(rules)
    }
}

#[derive(Default, Debug)]
pub struct Rules(Vec<Rule>, bool);
impl Rules {
    pub fn matches(&self,target:&str)->bool{
        let Some((host,p))=target.rsplit_once(':') else{return false};
        let Some(port)=parse_port(p) else{return false};
        let host=host.trim_end_matches('.').to_ascii_lowercase();
        let addr=ip(&host);
        self.0.iter().any(|r|r.matches(&host,addr,port))
    }
    pub fn environment(&self)->String{
        self.0.iter().map(|r|r.text(false)).collect::<Vec<_>>().join(",")
    }
    pub fn desktop(&self)->String{
        let mut result=Vec::new();
        // Chromium has built-in loopback exceptions. Remove them when disabled.
        if !self.1 {result.push("<-loopback>".into());}
        for r in &self.0 {
            if let Host::Suffix(s)=&r.host {
                result.push(Rule{host:Host::Exact(s.clone()),port:r.port}.text(true));
            }
            result.push(r.text(true));
        }
        result.join(";")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn compile(s:&str)->Rules {
        Config { flags:0, custom:s.into() }.with_env("","").unwrap()
    }
    #[test]
    fn defaults_do_not_inherit_or_expand_private_networks(){
        let r=Config::default().with_env("*","10.0.0.0/8").unwrap();
        assert_eq!(r.environment(),LOOPBACK);
        assert_eq!(r.desktop(),"localhost;127.0.0.1;[::1]");
        assert!(r.matches("[::1]:443"));
        assert!(!r.matches("10.0.0.1:443"));
        assert!(!r.matches("outside.example:443"));
        let off=compile("");
        assert_eq!(off.environment(),"");
        assert_eq!(off.desktop(),"<-loopback>");
        assert!(!off.matches("localhost:443"));
    }
    #[test]
    fn domains_are_label_bounded_and_ports_are_exact(){
        let r=compile("Git.Example.com:8443，*.team.test\n.intranet;localhost");
        assert!(r.matches("git.example.com.:8443"));
        assert!(!r.matches("git.example.com:443"));
        assert!(!r.matches("sub.git.example.com:8443"));
        assert!(r.matches("a.b.team.test:443"));
        assert!(!r.matches("team.test:443"));
        assert!(!r.matches("notteam.test:443"));
        assert!(r.matches("intranet:80") && r.matches("a.intranet:8080"));
        assert!(!r.matches("badintranet:80"));
        assert!(r.desktop().starts_with("<-loopback>;"));
    }
    #[test]
    fn address_and_network_boundaries(){
        let r=Config{flags:2,custom:"[2001:db8::7]:8443,192.0.2.1:80".into()}.with_env("","").unwrap();
        for p in ["10.255.255.255:443","172.16.0.0:80","172.31.255.255:80","192.168.1.2:1","[fdab::1]:443","[2001:db8::7]:8443","192.0.2.1:80"]{assert!(r.matches(p),"{p}")}
        for p in ["11.0.0.0:443","172.15.255.255:80","172.32.0.0:80","192.169.0.1:80","[fe80::1]:443","[2001:db8::7]:443","192.0.2.1:81","10.example.com:443"]{assert!(!r.matches(p),"{p}")}
        assert!(compile("0.0.0.0/0").matches("192.0.2.2:443"));
        assert!(compile("2001:db8::1/128").matches("[2001:db8::1]:80"));
        assert!(compile("*").matches("example.org:443"));
    }
    #[test]
    fn reject_invalid_rules(){
        for s in ["http://bad","host:0","host:65536","bad:abc","not * ok","[::1","10.0.0.0/33","2001::/129","*.","a..b","a@b","300.1.2.3","example.com/24"]{
            assert!(Rule::parse(s).is_none(),"{s}");
        }
    }
    #[test]
    fn merge_deduplicate_persist_and_export(){
        let cfg=Config{flags:5,custom:"git.local:8000\n*.corp.test".into()};
        let r=cfg.with_env("EXAMPLE.COM,localhost","example.com;git.local:8000").unwrap();
        let env=format!("{LOOPBACK},example.com,git.local:8000,*.corp.test");
        assert_eq!(r.environment(),env);
        let args=crate::desktop_args("http://127.0.0.1:17890",&r);
        for key in ["NO_PROXY","no_proxy"]{assert!(args.contains(&format!("{key}={env}")))}
        assert!(args.contains(&"--proxy-bypass-list=localhost;127.0.0.1;[::1];example.com;git.local:8000;*.corp.test".into()));
        let dir=env::temp_dir().join(format!("bypass-test-{}",std::process::id()));
        fs::create_dir(&dir).unwrap();
        assert_eq!(Config::load(&dir).unwrap().flags,1);
        cfg.save(&dir).unwrap();
        let saved=Config::load(&dir).unwrap();
        assert_eq!(saved.flags,5);
        assert_eq!(saved.custom,cfg.custom);
        Config::default().save(&dir).unwrap();
        assert_eq!(Config::load(&dir).unwrap().custom,"");
        fs::remove_dir_all(dir).unwrap();
    }
}
