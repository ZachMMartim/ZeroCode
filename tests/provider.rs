use zerocode::provider::{
    AdapterError, Invocation, ProviderAdapter, ProviderEvent, Registration, Role, prepare,
};

struct Plain;
struct Json;

impl ProviderAdapter for Plain {
    fn prepare(&self, prompt: &str) -> Result<Invocation, AdapterError> {
        Ok(Invocation {
            args: vec!["--plain"],
            stdin: prompt.as_bytes().to_vec(),
        })
    }

    fn decode(&self, record: &str) -> Result<ProviderEvent, AdapterError> {
        let reply = record
            .strip_prefix("answer=")
            .ok_or(AdapterError::InvalidRecord)?;
        Ok(ProviderEvent::Reply(reply.into()))
    }
}

impl ProviderAdapter for Json {
    fn prepare(&self, prompt: &str) -> Result<Invocation, AdapterError> {
        Ok(Invocation {
            args: vec!["--json"],
            stdin: serde_json::json!({"task":prompt}).to_string().into_bytes(),
        })
    }

    fn decode(&self, record: &str) -> Result<ProviderEvent, AdapterError> {
        let data: serde_json::Value =
            serde_json::from_str(record).map_err(|_| AdapterError::InvalidRecord)?;
        match data["reply"].as_str() {
            Some(text) => Ok(ProviderEvent::Reply(text.into())),
            None => Ok(ProviderEvent::Ignored),
        }
    }
}

const ENABLED: &[Registration] = &[
    Registration {
        provider: "plain",
        role: Role::Worker,
        adapter: &Plain,
    },
    Registration {
        provider: "json",
        role: Role::Worker,
        adapter: &Json,
    },
];

#[test]
fn two_protocols_share_one_call_site() {
    for (id, flag, body, reply) in [
        ("plain", "--plain", "check", "answer=ok"),
        ("json", "--json", r#"{"task":"check"}"#, r#"{"reply":"ok"}"#),
    ] {
        let turn = prepare(ENABLED, id, Role::Worker, "check").unwrap();
        assert_eq!(turn.provider(), id);
        assert_eq!(turn.role(), Role::Worker);
        assert_eq!(turn.invocation().args, [flag]);
        assert_eq!(turn.invocation().stdin, body.as_bytes());
        assert!(matches!(turn.decode(reply.as_bytes()), Ok(ProviderEvent::Reply(s)) if s == "ok"));
        assert!(matches!(
            turn.decode(b"broken"),
            Err(AdapterError::InvalidRecord)
        ));
    }
}

#[test]
fn no_fallback_for_missing_roles_providers_or_duplicate_entries() {
    for (entries, id, role) in [
        (ENABLED, "plain", Role::Reviewer),
        (ENABLED, "absent", Role::Worker),
        (&[][..], "plain", Role::Worker),
        (&[ENABLED[0], ENABLED[0]][..], "plain", Role::Worker),
    ] {
        assert!(matches!(
            prepare(entries, id, role, "task"),
            Err(AdapterError::Unavailable)
        ));
    }
}

#[test]
fn output_cannot_switch_decoders_or_authorize_actions() {
    let turn = prepare(ENABLED, "json", Role::Worker, "task").unwrap();
    assert!(matches!(
        turn.decode(b"answer=ok"),
        Err(AdapterError::InvalidRecord)
    ));
    assert!(matches!(
        turn.decode(br#"{"approved":true}"#),
        Ok(ProviderEvent::Ignored)
    ));
    assert!(matches!(
        turn.decode(&[0xff]),
        Err(AdapterError::InvalidRecord)
    ));
    assert!(matches!(
        turn.decode(&vec![b'x'; 1024 * 1024 + 1]),
        Err(AdapterError::FrameTooLarge)
    ));
}
