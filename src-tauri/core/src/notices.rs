//! Messages to Telegram, Discord, ntfy or an address of yours when a download finishes or fails for good.

use crate::types::*;
use serde_json::json;
use std::time::Duration;

/// Where a message goes and what it carries: the address, the type and the body.
fn letter(notice: &Notice, text: &str, job: Option<&Job>) -> (String, &'static str, String) {
    const JSON: &str = "application/json";
    match notice.kind {
        NoticeKind::Telegram => (format!("https://api.telegram.org/bot{}/sendMessage", notice.to.trim()), JSON, json!({ "chat_id": notice.chat.trim(), "text": text }).to_string()),
        NoticeKind::Discord => (notice.to.trim().into(), JSON, json!({ "content": text }).to_string()),
        NoticeKind::Ntfy => (notice.to.trim().into(), "text/plain; charset=utf-8", text.into()),
        NoticeKind::Webhook => {
            let about = job.map(|job| json!({ "title": job.probe.title, "url": job.probe.url, "author": job.probe.author, "state": job.state, "files": job.files, "list": job.list.as_ref().map(|list| &list.title) }));
            (notice.to.trim().into(), JSON, json!({ "text": text, "download": about }).to_string())
        }
    }
}

/// Sends one message. The error doesn't carry the address, because it can have a key in it.
pub fn send(notice: &Notice, text: &str, job: Option<&Job>) -> Result<(), String> {
    let (to, kind, body) = letter(notice, text, job);
    if !crate::links::is_web(&to) {
        return Err("The address must start with https:// or http://".into());
    }
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(20))).build().into();
    match agent.post(&to).header("content-type", kind).send(body) {
        Ok(_) => Ok(()),
        Err(ureq::Error::StatusCode(code)) => Err(format!("The service answered with error {code}")),
        Err(_) => Err("The service didn't answer".into()),
    }
}

/// Whether one of a list has to stay quiet, because more of the same list are on their way.
pub fn waits(notice: &Notice, job: &Job, jobs: &[Job]) -> bool {
    let Some(list) = job.list.as_ref().filter(|_| notice.grouped) else { return false };
    jobs.iter().any(|one| one.id != job.id && matches!(one.state, State::Waiting | State::Running) && one.list.as_ref().is_some_and(|other| other.title == list.title))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_service_gets_what_it_reads() {
        let notice = |kind, to: &str| Notice { kind, to: to.into(), chat: "7".into(), grouped: true };
        let (to, _, body) = letter(&notice(NoticeKind::Telegram, "12:ab"), "Hi", None);
        assert_eq!((to.as_str(), body.as_str()), ("https://api.telegram.org/bot12:ab/sendMessage", r#"{"chat_id":"7","text":"Hi"}"#));
        assert_eq!(letter(&notice(NoticeKind::Ntfy, "https://ntfy.sh/a"), "Hi", None).2, "Hi");
        assert!(send(&notice(NoticeKind::Webhook, "file:///etc/passwd"), "Hi", None).is_err());
    }

    #[test]
    fn a_list_says_it_once() {
        let choice = crate::choice::first(&Probe::light("https://a.com", "a"), &Settings::default());
        let job = |state| Job { state, list: Some(InList { title: "Films".into(), place: 1, count: 2 }), ..Job::new(Probe::light("https://a.com", "a"), choice.clone()) };
        let notice = Notice { kind: NoticeKind::Ntfy, to: String::new(), chat: String::new(), grouped: true };
        let (one, other) = (job(State::Done), job(State::Waiting));
        assert!(waits(&notice, &one, &[one.clone(), other]));
        assert!(!waits(&notice, &one, &[one.clone(), job(State::Failed)]));
    }
}
