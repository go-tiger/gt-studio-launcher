const FORBIDDEN: &[char] = &['<', '>', ':', '"', '|', '?', '*', '\\'];

pub fn is_safe_rel_path(path: &str) -> bool {
    if path.is_empty() || path.starts_with('/') {
        return false;
    }
    path.split('/').all(|segment| {
        !segment.is_empty()
            && segment != "."
            && segment != ".."
            && !segment.ends_with('.')
            && !segment.ends_with(' ')
            && !segment
                .chars()
                .any(|c| c.is_control() || FORBIDDEN.contains(&c))
    })
}

pub fn is_safe_slug(slug: &str) -> bool {
    !slug.is_empty()
        && slug.len() <= 64
        && slug
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && !slug.starts_with('-')
        && !slug.ends_with('-')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_unsafe_paths() {
        for bad in [
            "",
            "/etc/passwd",
            "../x",
            "a/../b",
            "a//b",
            "./a",
            "C:/x",
            "a\\b",
            "mods/x.jar.",
            "mods/x .jar ",
            "a/b:c",
            "con\u{0}",
        ] {
            assert!(!is_safe_rel_path(bad), "{bad:?}");
        }
    }

    #[test]
    fn accepts_normal_paths() {
        for good in [
            "mods/fabric-api-0.170.0+26.3.jar",
            "config/a/b.toml",
            "mods/한글.jar",
        ] {
            assert!(is_safe_rel_path(good), "{good:?}");
        }
    }

    #[test]
    fn slug_rules() {
        assert!(is_safe_slug("m1-test"));
        assert!(!is_safe_slug("../x"));
        assert!(!is_safe_slug("-a"));
        assert!(!is_safe_slug("A"));
    }
}
