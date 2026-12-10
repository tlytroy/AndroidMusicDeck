fn main() {
    let targets = [
        "http://music.163.com/api/search/get?s=test&type=1&limit=1",
        "https://music.163.com/",
        "https://www.baidu.com/",
        "https://p1.music.126.net/",
    ];
    for url in targets {
        let t = std::time::Instant::now();
        let r = ureq::AgentBuilder::new()
            .timeout(std::time::Duration::from_secs(4))
            .user_agent("Mozilla/5.0")
            .build()
            .get(url)
            .set("Referer", "https://music.163.com/")
            .call();
        match r {
            Ok(resp) => {
                let mut s = String::new();
                let _ = std::io::Read::read_to_string(&mut resp.into_reader(), &mut s);
                println!("OK  {url} {} bytes {:?}", s.len(), t.elapsed());
            }
            Err(e) => println!("ERR {url} {e} {:?}", t.elapsed()),
        }
    }
}
