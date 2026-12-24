// Only active in the disposable loopback test created by desktop/smoke.py.
impl Panel {
    fn finish_probe(cx: &mut gpui::AsyncApp) {
        let items = crate::WINDOWS.with_borrow(|m| m.values().copied().collect::<Vec<_>>());
        for h in items {
            let _ = h.update(cx, |p, _, _| p.request_window_close());
        }
    }
    fn check_windows(&self, output: std::path::PathBuf, url: String, cx: &mut Context<Self>) {
        use std::{fs, io::Write, time::Duration};
        let primary = (self.id, self.win);
        self.send(browser("window", self.here()));
        cx.spawn(async move |_, cx| {
            let mut second = 0;
            let mut stage = 0;
            let mut last = String::new();
            for _ in 0..150 {
                cx.background_executor().timer(Duration::from_millis(350)).await;
                let windows = crate::WINDOWS.with_borrow(|m| m.values().copied().collect::<Vec<_>>());
                let mut diagnostic = String::new();
                let mut first_ok = false;
                for window in windows {
                    let _ = window.update(cx, |p,w,cx| {
                        let Some(v)=&p.desktop else {return};
                        let rows=list(&p.browser["tabs"]);
                        let private=v.private && p.win==0 && v.bound==0;
                        let ready=v.attached && v.inset.is_some_and(|n|n>0) && !v.failed && v.status.is_none() && p.width>0;
                        let full=w.is_fullscreen();
                        let address=p.address().0;
                        let page=name(&p.browser["caption"]).contains("Cove private check");
                        diagnostic.push_str(&format!(" | {} ready {ready} bound {} private {private} full {full} rows {} menu {} ext {} pins {} address {} page {page} failed {}",
                            p.id,p.win!=0,rows.len(),p.browser["menu"],p.browser["extensions"],
                            list(&p.browser["actions"]).len(),!address.is_empty(),v.failed));
                        if (p.id,p.win)==primary {
                            first_ok=ready && name(&p.here()["url"])==url && !address.is_empty();
                            return;
                        }
                        if !ready {return;}
                        match stage {
                            0 if p.win!=0 && p.win!=primary.1 && p.home() => {
                                second=p.win;
                                w.toggle_fullscreen();
                                stage=1;
                            }
                            1 if p.win==second && full => {
                                w.toggle_fullscreen();
                                stage=2;
                            }
                            2 if p.win==second && !full => {
                                p.send(json!({"op":"navigate","mode":"private","text":url.replace("/next","/private")}));
                                stage=3;
                            }
                            3 if private && page && !rows.is_empty() && !address.is_empty() => {
                                w.toggle_fullscreen();
                                stage=4;
                            }
                            4 if private && page && full => {
                                w.toggle_fullscreen();
                                stage=5;
                            }
                            5 if private && !full => {
                                p.act(nav("address",""),cx);
                                stage=6;
                            }
                            6 if private && p.form.is_some() => {
                                p.key(&url.replace("/next","/isolated"),32,cx);
                                p.key("\r",0,cx);
                                stage=7;
                            }
                            7 if private && name(&p.browser["caption"]).contains("Cove isolated check")
                                && !address.is_empty() && !rows.is_empty() => {
                                stage=8;
                            }
                            _=>{}
                        }
                    });
                }
                if last!=diagnostic {
                    if let Ok(mut f)=fs::OpenOptions::new().create(true).append(true).open(output.with_extension("trace")){
                        let _=writeln!(f,"Probe {stage}{diagnostic}");
                    }
                    last=diagnostic;
                }
                if stage==8 && first_ok {
                    let _=fs::write(&output,"PASS");
                    Self::finish_probe(cx);
                    return;
                }
            }
            let _=fs::write(output,format!("Window check timed out at stage {stage}"));
        }).detach();
    }
}
