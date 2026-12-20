//! Save local profile metadata. Provider IDs are labels until a host enables a role.
use super::{KeyCode, Profile, Role};

#[derive(Default)]
pub(super) struct Form {
    fields: Vec<String>,
    input: String,
    role: Option<Role>,
    notice: &'static str,
}

impl Form {
    pub(super) fn key(&mut self, key: KeyCode) -> Option<Profile> {
        use KeyCode::*;
        self.notice = "";
        if self.fields.len() == 3 {
            match key {
                Char('1') => self.role = Some(Role::Worker),
                Char('2') => self.role = Some(Role::Coordinator),
                Char('3') => self.role = Some(Role::Reviewer),
                Char('4') => self.role = Some(Role::Consultant),
                Enter if self.role.is_some() => {
                    return Some(Profile {
                        name: self.fields[0].clone(),
                        provider: self.fields[1].clone(),
                        model: self.fields[2].clone(),
                        role: self.role?,
                    });
                }
                _ => self.notice = "Choose a role with 1 to 4",
            }
        } else {
            match key {
                Enter if self.input.trim().is_empty() => self.notice = "Enter a value",
                Enter => {
                    self.fields.push(self.input.trim().to_owned());
                    self.input.clear();
                }
                Backspace => {
                    self.input.pop();
                }
                Char(c)
                    if self.fields.is_empty()
                        && !c.is_control()
                        && !matches!(c,'\u{2028}'..='\u{202e}'|'\u{2066}'..='\u{2069}') =>
                {
                    let candidate = format!("{}{c}", self.input);
                    if candidate.len() <= 96 && ratatui::text::Span::raw(&candidate).width() <= 24 {
                        self.input = candidate;
                    } else {
                        self.notice = "Name too long"
                    }
                }
                Char(c)
                    if self.input.len() < 22
                        && (c.is_ascii_alphanumeric() || "-._/:".contains(c)) =>
                {
                    self.input.push(c)
                }
                Char(_) => self.notice = "Use a short ID without spaces",
                _ => {}
            }
        }
        None
    }

    pub(super) fn lines(&self) -> Vec<String> {
        let mut rows = vec![
            "New local profile".into(),
            "No live adapter. Never enter a key.".into(),
            String::new(),
        ];
        if self.fields.len() == 3 {
            rows.push("1 Worker         2 Coordinator".into());
            rows.push("3 Reviewer       4 Consultant".into());
            rows.push(
                self.role
                    .map_or_else(|| "Choose a role".into(), |r| format!("Selected   {r:?}")),
            );
            rows.push("Enter  Save profile    Esc  Cancel".into());
        } else {
            rows.push(["Profile name", "Provider ID", "Model ID"][self.fields.len()].to_owned());
            rows.push(format!("> {}_", self.input));
            rows.push("Enter  Next    Esc  Cancel".into());
        }
        rows.push(self.notice.into());
        rows
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn profile_requires_all_fields_and_explicit_role() {
        let mut form = Form::default();
        assert!(form.key(KeyCode::Enter).is_none());
        for value in ["Mira", "fixture", "small"] {
            for c in value.chars() {
                form.key(KeyCode::Char(c));
            }
            assert!(form.key(KeyCode::Enter).is_none());
        }
        assert!(form.key(KeyCode::Enter).is_none());
        form.key(KeyCode::Char('4'));
        let profile = form.key(KeyCode::Enter).unwrap();
        assert_eq!(profile.role, Role::Consultant);
        assert_eq!(profile.provider, "fixture");
        assert_eq!(profile.model, "small");
    }
}
