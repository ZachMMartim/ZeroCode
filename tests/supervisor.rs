use zerocode::provider::{
    AdapterError, Invocation, MAX_RECORD_BYTES, ProviderAdapter, ProviderEvent, Registration, Role,
    prepare,
};
use zerocode::supervisor::{Completion, OutputError, TurnOutput};

struct Synthetic;

impl ProviderAdapter for Synthetic {
    fn prepare(&self, _: &str) -> Result<Invocation, AdapterError> {
        Ok(Invocation {
            args: vec![],
            stdin: vec![],
        })
    }

    fn decode(&self, record: &str) -> Result<ProviderEvent, AdapterError> {
        match record {
            "wait" => Ok(ProviderEvent::Progress),
            "unknown" => Ok(ProviderEvent::Ignored),
            "fail" => Ok(ProviderEvent::Failed),
            text if text.starts_with('=') && text.len() > 1 => {
                Ok(ProviderEvent::Reply(text[1..].into()))
            }
            _ => Err(AdapterError::InvalidRecord),
        }
    }
}

fn output() -> TurnOutput {
    let entries = [Registration {
        provider: "demo",
        role: Role::Worker,
        adapter: &Synthetic,
    }];
    TurnOutput::new(prepare(&entries, "demo", Role::Worker, "fixture").unwrap())
}

#[test]
fn every_split_including_utf8_and_crlf_yields_the_same_reply() {
    let stream = "unknown\r\nwait\n=東京\r\n".as_bytes();
    for split in 0..=stream.len() {
        let mut out = output();
        out.stdout(&stream[..split]).unwrap();
        out.stderr(b"=fake\n").unwrap();
        out.stdout(&stream[split..]).unwrap();
        assert_eq!(out.finish(Completion::CleanExit).unwrap(), "東京");
    }
    let mut out = output();
    out.stdout(b"=final").unwrap();
    assert_eq!(out.finish(Completion::CleanExit).unwrap(), "final");
}

#[test]
fn rejects_overlong_unterminated_frames_before_eof_but_allows_maximum_crlf() {
    let frame = vec![b'='; MAX_RECORD_BYTES];
    let mut out = output();
    out.stdout(&frame).unwrap();
    out.stdout(b"\r").unwrap();
    out.stdout(b"\n").unwrap();
    assert_eq!(
        out.finish(Completion::CleanExit).unwrap().len(),
        MAX_RECORD_BYTES - 1
    );
    let mut out = output();
    out.stdout(&frame).unwrap();
    assert_eq!(
        out.stdout(b"x"),
        Err(OutputError::Record(AdapterError::FrameTooLarge))
    );
    assert!(out.finish(Completion::CleanExit).is_err());
}

#[test]
fn both_pipes_share_one_budget_including_delimiters() {
    let flood = vec![0xff; 8 * 1024 * 1024 - 4];
    for excess in [false, true] {
        let mut out = output();
        out.stderr(&flood).unwrap();
        out.stdout(b"=a\r\n").unwrap();
        if excess {
            assert_eq!(out.stderr(b"x"), Err(OutputError::TotalLimit));
            assert_eq!(
                out.finish(Completion::CleanExit),
                Err(OutputError::TotalLimit)
            );
        } else {
            assert_eq!(out.finish(Completion::CleanExit).unwrap(), "a");
        }
    }
}

#[test]
fn invalid_records_and_duplicate_replies_fail_permanently() {
    for bytes in [
        b"=ok\n=again\n".as_slice(),
        b"=ok\nfail\n",
        b"fail\n",
        b"=ok\nbad\n",
        b"\xff\n",
    ] {
        let mut out = output();
        let error = out.stdout(bytes).unwrap_err();
        assert_eq!(out.stdout(b"=late\n"), Err(error));
        assert_eq!(out.finish(Completion::CleanExit), Err(error));
    }
}

#[test]
fn require_a_complete_reply_and_a_clean_exit() {
    for bytes in [b"wait\nunknown\n".as_slice(), b"=ok\n=late", b"=\xe6"] {
        let mut out = output();
        out.stdout(bytes).unwrap();
        assert!(out.finish(Completion::CleanExit).is_err());
    }
    for end in [
        Completion::ExitFailure,
        Completion::Cancelled,
        Completion::Incomplete,
    ] {
        let mut out = output();
        out.stdout(b"=ok\n").unwrap();
        assert!(out.finish(end).is_err());
    }
}
