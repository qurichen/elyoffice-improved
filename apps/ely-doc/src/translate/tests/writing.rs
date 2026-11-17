use super::*;
use crate::trace::Origin;

#[test]
fn writing_sends_both_roles_and_only_the_explicit_prompt() {
    let (config, job) = serve(200, answer("欢迎加入！"), String::new());
    let prompt = "写一段欢迎词，语气自然，不要翻译。";
    assert_eq!(transport::write(&config, prompt, None, &AtomicBool::new(false)).unwrap(), "欢迎加入！");
    let wire = job.join().unwrap();
    let body: Value = serde_json::from_str(wire.split_once("\r\n\r\n").unwrap().1).unwrap();
    assert_eq!(body["model"], "fixture-model");
    assert_eq!(body["messages"].as_array().unwrap().len(), 2);
    assert_eq!(body["messages"][0]["role"], "system");
    assert!(body["messages"][0]["content"].as_str().unwrap().contains("writing assistant"));
    assert_eq!(body["messages"][1], json!({"role":"user", "content":prompt}));
    assert_eq!(body["stream"], false);
    assert_eq!(body["store"], false);
    assert!(!wire.contains("Authorization:") && !wire.contains("Translate the user's text"));
}

#[test]
fn disabled_empty_oversize_and_cancelled_writing_never_connect() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let mut config = connection(format!("http://{}/api", listener.local_addr().unwrap()));
    let off = AtomicBool::new(false);
    config.enabled = false;
    assert_eq!(transport::write(&config, "write", None, &off), Err(Failure::Disabled));
    config.enabled = true;
    assert_eq!(transport::write(&config, "write", None, &AtomicBool::new(true)), Err(Failure::Disabled));
    assert_eq!(transport::write(&config, " \n", None, &off), Err(Failure::Empty));
    assert_eq!(transport::write(&config, &"中".repeat(6000), None, &off), Err(Failure::TooLong));
    listener.set_nonblocking(true).unwrap();
    assert!(listener.accept().is_err());
}

#[test]
fn writing_rejects_truncated_refused_or_tool_responses() {
    for body in [
        json!({"choices":[{"finish_reason":"length","message":{"role":"assistant","content":"partial"}}]}),
        json!({"choices":[{"finish_reason":"stop","message":{"role":"assistant","content":"text","refusal":"refused"}}]}),
        json!({"choices":[{"finish_reason":"stop","message":{"role":"assistant","content":"text","tool_calls":[]}}]}),
    ] {
        let (config, job) = serve(200, body.to_string(), String::new());
        assert_eq!(transport::write(&config, "write", None, &AtomicBool::new(false)), Err(Failure::Response));
        job.join().unwrap();
    }
}

#[test]
fn writing_preserves_full_paragraphs_and_invisible_characters() {
    let output = format!("首段\u{200B}\n\n{}\ntail", "中".repeat(12000));
    let (config, job) = serve(200, answer(&output), String::new());
    assert_eq!(transport::write(&config, "写文章", None, &AtomicBool::new(false)).unwrap(), output);
    job.join().unwrap();
}

#[test]
fn generated_origin_is_distinct_from_translation_without_a_fake_language_target() {
    let origin = Origin { model: "fixture\u{202E}model".into(), target: None };
    let body = "文章\u{200B}\n原样保留";
    let copied = origin.marked_copy(body);
    assert_eq!(copied, format!("[[ElyOffice AI generated text]]\nRequested model: fixture⟦U+202E⟧model\n\n{body}"));
    assert!(!copied.contains("Target:") && !copied.contains("AI translation]]"));
}
