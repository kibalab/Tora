use super::projects::Entry;
use super::settings::prepare;
use serde_json::json;
use tora_core::{config, yaml};

fn map() -> Entry {
    Entry {
        path: "plugins/map".into(),
        slug: "map".into(),
        label: None,
    }
}
fn chat() -> Entry {
    Entry {
        path: "plugins/chat".into(),
        slug: "chat".into(),
        label: Some("채팅".into()),
    }
}
fn home() -> Entry {
    Entry::default()
}
fn read(s: &str) -> serde_json::Value {
    yaml(s, "tora.yml").unwrap()
}

#[test]
fn comments_follow_entries_and_explicit_slugs_survive() {
    let heading = "\u{feff}# My wiki\r\ntitle:    \"Wiki\"  # title\r\n";
    let footer = "# locale suggestions\r\naliases: [[안녕, hello]]\r\n";
    let rows="projects:\r\n  # map docs\r\n  - path: plugins/map # map path\r\n  # chat docs\r\n  - path: plugins/chat\r\n    label: 채팅 # chat label\r\n    slug: chat\r\n";
    let original = format!("{heading}{rows}{footer}");
    let next = prepare(&original, &[chat(), home(), map()]).unwrap();
    assert_eq!(next, prepare(&original, &[chat(), home(), map()]).unwrap());
    assert!(next.starts_with(heading) && next.contains(footer));
    assert!(!next.replace("\r\n", "").contains('\n'));
    assert!(next.contains("# chat docs\r\n  - path: plugins/chat\r\n    label: 채팅 # chat label"));
    assert!(next.contains("# map docs\r\n  - path: plugins/map # map path"));
    assert_eq!(
        read(&next)["projects"],
        json!([{"path":"plugins/chat","slug":"chat","label":"채팅"},{"path":"plugins/map"}])
    );
    assert_eq!(config(&next).unwrap()["projectPosition"], 1);
    let label = "채팅: #지원 \"123\"";
    let update = Entry {
        slug: "messages".into(),
        label: Some(label.into()),
        ..chat()
    };
    let revised = prepare(&next, &[home(), map(), update]).unwrap();
    assert!(revised.contains("# chat label"));
    assert!(!revised.contains("projectPosition"));
    assert_eq!(read(&revised)["projects"][1]["label"], label);
    assert_eq!(
        prepare(&revised, &[home()]).unwrap(),
        format!("{heading}{footer}")
    );
}
#[test]
fn comment_only_inline_and_missing_trailing_newline() {
    for initial in [
        "",
        "# hello\n",
        "{}",
        r#"{"title":"Docs","projects":[{"path":"app"}]}"#,
        "title: A",
    ] {
        let next = prepare(initial, &[map(), chat(), home()]).unwrap();
        assert_eq!(
            read(&next)["projects"],
            json!([{"path":"plugins/map"},{"path":"plugins/chat","label":"채팅"}])
        );
        assert_eq!(config(&next).unwrap()["projectPosition"], 2);
        if initial.starts_with('#') {
            assert!(next.starts_with("# hello"));
        }
        if !initial.is_empty() && !initial.ends_with('\n') {
            assert!(!next.ends_with('\n'));
        }
        let update = Entry {
            label: None,
            ..chat()
        };
        let final_text = prepare(&next, &[home(), update]).unwrap();
        assert_eq!(
            read(&final_text)["projects"],
            json!([{"path":"plugins/chat"}])
        );
        assert!(!final_text.contains("projectPosition"));
    }
}
#[test]
fn unsupported_yaml_cannot_lose_existing_entries() {
    for items in [
        vec![map()],
        vec![home(), map(), map()],
        vec![home(), home()],
    ] {
        assert_eq!(prepare("title: Docs\n", &items).unwrap_err().status, 422);
    }
    for source in [
        "projects: [",
        "projects: [{ path: a, custom: true }]",
        "projects: [{ path: a }, { path: a }]",
        "projects: &shared [{ path: a }]\naliases: *shared\n",
        "title: &name Title\nprojects: [{ path: a, label: *name }]\n",
    ] {
        assert_eq!(prepare(source, &[home(), map()]).unwrap_err().status, 422);
    }
}
