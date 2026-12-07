// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! Pure automatic initials generator producing 1 to 3 uppercase initials from project names.

pub fn generate_project_initials(project_name: &str) -> String {
    let words: Vec<&str> = project_name
        .split(|c: char| !c.is_alphanumeric())
        .filter(|segment| !segment.is_empty())
        .collect();

    if words.len() >= 2 {
        let mut out = String::new();
        for word in words.iter().take(3) {
            if let Some(first_char) = word.chars().next() {
                if let Some(upper) = first_char.to_uppercase().next() {
                    out.push(upper);
                }
            }
        }
        if !out.is_empty() {
            return out;
        }
    }

    if let Some(single) = words.first() {
        let camel_caps = extract_camel_boundaries(single);
        if camel_caps.chars().count() >= 2 {
            return camel_caps.chars().take(3).collect();
        }

        let mut out = String::new();
        for ch in single.chars().take(2) {
            if let Some(upper) = ch.to_uppercase().next() {
                out.push(upper);
            }
        }
        if !out.is_empty() {
            return out;
        }
    }

    if let Some(symbol) = project_name.chars().find(|c| !c.is_whitespace()) {
        if let Some(upper) = symbol.to_uppercase().next() {
            return upper.to_string();
        }
    }

    "P".to_string()
}

fn extract_camel_boundaries(word: &str) -> String {
    let mut caps = String::new();
    let mut prev_was_lower_or_digit = false;

    for (idx, ch) in word.chars().enumerate() {
        if idx == 0 {
            if ch.is_uppercase() {
                if let Some(upper) = ch.to_uppercase().next() {
                    caps.push(upper);
                }
            }
        } else if ch.is_uppercase() && prev_was_lower_or_digit {
            if let Some(upper) = ch.to_uppercase().next() {
                caps.push(upper);
            }
        }
        prev_was_lower_or_digit = ch.is_lowercase() || ch.is_numeric();
    }

    caps
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_clean_uppercase_initials_across_naming_styles_and_unicode() {
        assert_eq!(generate_project_initials("Save The Plan"), "STP");
        assert_eq!(generate_project_initials("Local Vault"), "LV");
        assert_eq!(generate_project_initials("One Two Three Four Five"), "OTT");
        assert_eq!(generate_project_initials("SaveThePlan"), "STP");
        assert_eq!(generate_project_initials("LocalVault"), "LV");
        assert_eq!(generate_project_initials("obsidian"), "OB");
        assert_eq!(generate_project_initials("x"), "X");
        assert_eq!(generate_project_initials("Étoile Nordique Ālpha"), "ÉNĀ");
        assert_eq!(generate_project_initials("λambda ωmega"), "ΛΩ");
        assert_eq!(generate_project_initials("北極 計画 零"), "北計零");
        assert_eq!(generate_project_initials("ßeta Projekt"), "SP");
        assert_eq!(generate_project_initials("   "), "P");
    }
}
