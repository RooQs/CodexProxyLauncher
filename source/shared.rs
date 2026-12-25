use std::{env,fs,path::{Path,PathBuf},os::unix::fs::{MetadataExt,PermissionsExt}};
pub fn dir()->PathBuf{
    PathBuf::from(env::var_os("HOME").expect("HOME")).join("Library/Application Support/CodexProxyLauncher")
}
pub fn valid_cli(p:&Path)->bool{
    if !p.is_absolute() || p.to_string_lossy().contains(['\t','\n']) {return false}
    let Ok(target)=p.canonicalize() else{return false};
    if matches!(target.file_name().and_then(|s|s.to_str()),Some("codex-proxy"|"CodexProxyLauncher"|"codexp")){return false}
    let Ok(m)=target.metadata() else{return false};
    if !m.is_file() || m.permissions().mode()&0o111==0{return false}
    if let Ok(exe)=env::current_exe(){
        for n in ["codex-proxy","CodexProxyLauncher"]{
            if let Ok(other)=exe.with_file_name(n).metadata(){
                if other.dev()==m.dev()&&other.ino()==m.ino(){return false}
            }
        }
    }
    true
}
pub fn cli_candidates(apps:&[String],manual:&str)->Vec<PathBuf>{
    let home=PathBuf::from(env::var_os("HOME").unwrap_or_default());
    let mut paths=vec![PathBuf::from(manual),"/opt/homebrew/bin/codex".into(),"/usr/local/bin/codex".into()];
    for base in [".local/bin",".npm-global/bin",".bun/bin","Library/pnpm",".local/share/pnpm",".volta/bin",".asdf/shims",".local/share/mise/shims","bin"]{
        paths.push(home.join(base).join("codex"));
    }
    for base in [".nvm/versions/node",".local/share/fnm/node-versions","Library/Application Support/fnm/node-versions",".fnm/node-versions",".local/share/mise/installs/node"]{
        if let Ok(entries)=fs::read_dir(home.join(base)){
            for e in entries.flatten(){
                paths.push(e.path().join("bin/codex"));
                paths.push(e.path().join("installation/bin/codex"));
            }
        }
    }
    for dir in env::split_paths(&env::var_os("PATH").unwrap_or_default()){
        if dir.is_absolute() && !dir.to_string_lossy().contains(".app/"){paths.push(dir.join("codex"))}
    }
    for app in apps{
        let base=Path::new(app).join("Contents/Resources");
        let cli=base.join("codex-cli/CodexCLI.app/Contents/MacOS/codex");
        paths.push(if cli.is_file(){cli}else{base.join("codex-cli/bin/codex")});
        paths.push(base.join("codex"));
    }
    let mut seen=std::collections::HashSet::new();
    paths.into_iter().filter(|p|valid_cli(p)&&seen.insert(p.canonicalize().unwrap_or_default())).collect()
}
pub const KEYS:[&str;8]=["HTTP_PROXY","HTTPS_PROXY","http_proxy","https_proxy","ALL_PROXY","all_proxy","NO_PROXY","no_proxy"];
pub fn value<'a>(key:&str,url:&'a str)->&'a str {
    if key.eq_ignore_ascii_case("NO_PROXY"){"localhost,127.0.0.1,::1"}else{url}
}
