/// Keep only `name: instruction` lines whose name passes `is_member`.
pub fn parse_plan(text: &str, is_member: impl Fn(&str) -> bool) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|l| {
            let (name, task) = l
                .trim()
                .trim_start_matches(['-', '*', ' '])
                .split_once(':')?;
            let name = name.trim().trim_matches('`');
            is_member(name).then(|| (name.to_string(), task.trim().to_string()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn parses_plan() {
        let plan = super::parse_plan(
            "계획:\n- coder: 짜라\n`ghost`: x\n`coder`: 고쳐라",
            |n| n == "coder",
        );
        assert_eq!(
            plan,
            [
                ("coder".into(), "짜라".into()),
                ("coder".into(), "고쳐라".into())
            ]
        );
    }
}
