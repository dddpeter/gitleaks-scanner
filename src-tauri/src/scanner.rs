use regex::Regex;

/// Test a regex pattern against test input. Returns true if matches.
pub fn test_regex_pattern(pattern: &str, test_input: &str) -> Result<bool, String> {
    let re = Regex::new(pattern).map_err(|e| format!("正则语法错误: {}", e))?;
    Ok(re.is_match(test_input))
}

/// Apply FP rules using actual regex matching (not SQL LIKE).
/// Checks file_path, secret, rule_id, and commit_msg fields.
#[allow(dead_code)]
pub fn is_false_positive(
    pattern: &str,
    file_path: &str,
    secret: &str,
    rule_id: &str,
    commit_msg: &str,
) -> bool {
    if let Ok(re) = Regex::new(pattern) {
        let haystack = format!("{} {} {} {}", file_path, secret, rule_id, commit_msg);
        re.is_match(&haystack)
    } else {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::test_regex_pattern;

    #[test]
    fn test_regex_pattern_matches() {
        assert!(test_regex_pattern(r"\b\w+@example\.com\b", "user@example.com").unwrap());
    }

    #[test]
    fn test_regex_pattern_no_match() {
        assert!(!test_regex_pattern(r"^\d+$", "abc").unwrap());
    }

    #[test]
    fn test_regex_pattern_invalid_syntax_returns_error() {
        // Unclosed group must surface a syntax error, not panic.
        let result = test_regex_pattern("(unclosed", "anything");
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("正则语法错误"));
    }

    #[test]
    fn test_regex_pattern_empty_input_no_panic() {
        assert!(!test_regex_pattern(r"secret", "").unwrap());
    }
}
