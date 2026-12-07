// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! Deterministic parser extracting unique double bracket Category Backlinks and hashtag Topics
//! while ignoring fenced code blocks and inline backtick code spans.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedBacklink {
    pub target_name: String,
    pub target_normalized: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedTopic {
    pub display_tag: String,
    pub tag_normalized: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ParsedEntryMetadata {
    pub backlinks: Vec<ParsedBacklink>,
    pub topics: Vec<ParsedTopic>,
}

pub fn parse_entry_markdown(markdown: &str) -> ParsedEntryMetadata {
    let scrubbed = mask_code_regions(markdown);
    let mut result = ParsedEntryMetadata::default();

    let chars: Vec<char> = scrubbed.chars().collect();
    let len = chars.len();
    let mut idx = 0;

    while idx < len {
        if idx + 1 < len && chars[idx] == '[' && chars[idx + 1] == '[' {
            if let Some((raw_inside, after_closing_idx)) = read_double_bracket_span(&chars, idx + 2)
            {
                let target_part = raw_inside.split('|').next().unwrap_or("").trim();
                let collapsed = collapse_internal_whitespace(target_part);
                if !collapsed.is_empty() {
                    let normalized = collapsed.to_lowercase();
                    if !result
                        .backlinks
                        .iter()
                        .any(|b| b.target_normalized == normalized)
                    {
                        result.backlinks.push(ParsedBacklink {
                            target_name: collapsed,
                            target_normalized: normalized,
                        });
                    }
                }
                idx = after_closing_idx;
                continue;
            }
        }

        if chars[idx] == '#' && is_valid_hashtag_boundary(&chars, idx) {
            let (tag, next_idx) = read_hashtag_token(&chars, idx + 1);
            if !tag.is_empty() {
                let normalized = tag.to_lowercase();
                if !result
                    .topics
                    .iter()
                    .any(|t| t.tag_normalized == normalized)
                {
                    result.topics.push(ParsedTopic {
                        display_tag: tag,
                        tag_normalized: normalized,
                    });
                }
                idx = next_idx;
                continue;
            }
        }

        idx += 1;
    }

    result
}

fn mask_code_regions(markdown: &str) -> String {
    let mut un_fenced = String::with_capacity(markdown.len());
    let mut active_fence: Option<(char, usize)> = None;

    for line in markdown.split_inclusive('\n') {
        let trimmed_start = line.trim_start_matches(' ');
        let leading_spaces = line.len() - trimmed_start.len();

        if let Some((fence_char, fence_len)) = active_fence {
            if leading_spaces <= 3 && is_closing_fence_line(trimmed_start, fence_char, fence_len) {
                active_fence = None;
            }
            un_fenced.push('\n');
            continue;
        }

        if leading_spaces <= 3 {
            if let Some((fence_char, fence_len)) = detect_opening_fence(trimmed_start) {
                active_fence = Some((fence_char, fence_len));
                un_fenced.push('\n');
                continue;
            }
        }

        un_fenced.push_str(line);
    }

    mask_inline_backtick_spans(&un_fenced)
}

fn detect_opening_fence(trimmed_line: &str) -> Option<(char, usize)> {
    let first = trimmed_line.chars().next()?;
    if first != '`' && first != '~' {
        return None;
    }
    let count = trimmed_line.chars().take_while(|&c| c == first).count();
    if count < 3 {
        return None;
    }
    let rest = &trimmed_line[count..];
    if first == '`' && rest.trim_end_matches(['\r', '\n']).contains('`') {
        return None;
    }
    Some((first, count))
}

fn is_closing_fence_line(trimmed_line: &str, fence_char: char, min_len: usize) -> bool {
    let count = trimmed_line
        .chars()
        .take_while(|&c| c == fence_char)
        .count();
    if count < min_len {
        return false;
    }
    let rest = &trimmed_line[count..];
    rest.chars().all(|c| c == ' ' || c == '\t' || c == '\r' || c == '\n')
}

fn mask_inline_backtick_spans(input: &str) -> String {
    let chars: Vec<char> = input.chars().collect();
    let len = chars.len();
    let mut out = String::with_capacity(input.len());
    let mut idx = 0;

    while idx < len {
        if chars[idx] == '`' {
            let run_len = chars[idx..].iter().take_while(|&&c| c == '`').count();
            if let Some(close_start) = find_matching_backtick_run(&chars, idx + run_len, run_len) {
                out.push(' ');
                idx = close_start + run_len;
                continue;
            } else {
                for _ in 0..run_len {
                    out.push('`');
                }
                idx += run_len;
                continue;
            }
        }
        out.push(chars[idx]);
        idx += 1;
    }

    out
}

fn find_matching_backtick_run(chars: &[char], start_idx: usize, target_len: usize) -> Option<usize> {
    let len = chars.len();
    let mut idx = start_idx;
    while idx < len {
        if chars[idx] == '`' {
            let run_len = chars[idx..].iter().take_while(|&&c| c == '`').count();
            if run_len == target_len {
                return Some(idx);
            }
            idx += run_len;
        } else {
            idx += 1;
        }
    }
    None
}

fn read_double_bracket_span(chars: &[char], start_idx: usize) -> Option<(String, usize)> {
    let len = chars.len();
    let mut idx = start_idx;
    let mut collected = String::new();

    while idx < len {
        let ch = chars[idx];
        if ch == '\n' || ch == '\r' || ch == '[' {
            return None;
        }
        if ch == ']' {
            if idx + 1 < len && chars[idx + 1] == ']' {
                return Some((collected, idx + 2));
            }
            return None;
        }
        collected.push(ch);
        idx += 1;
    }

    None
}

fn collapse_internal_whitespace(input: &str) -> String {
    let mut out = String::new();
    for word in input.split_whitespace() {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(word);
    }
    out
}

fn is_valid_hashtag_boundary(chars: &[char], hash_idx: usize) -> bool {
    if hash_idx + 1 < chars.len() && chars[hash_idx + 1] == '#' {
        return false;
    }
    if hash_idx == 0 {
        return true;
    }
    let prev = chars[hash_idx - 1];
    if prev.is_alphanumeric() || prev == '_' || prev == '#' || prev == '/' || prev == '&' {
        return false;
    }
    true
}

fn read_hashtag_token(chars: &[char], start_idx: usize) -> (String, usize) {
    let len = chars.len();
    if start_idx >= len {
        return (String::new(), start_idx);
    }

    let first = chars[start_idx];
    if !first.is_alphabetic() {
        return (String::new(), start_idx);
    }

    let mut token = String::new();
    let mut idx = start_idx;
    while idx < len && token.chars().count() < 64 {
        let ch = chars[idx];
        if ch.is_alphanumeric() || ch == '_' {
            token.push(ch);
            idx += 1;
        } else {
            break;
        }
    }

    (token, idx)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_unique_backlinks_and_topics_while_ignoring_fenced_and_inline_code() {
        let sample = "\
# Release Heading
Reviewing [[Architecture Specs]] and [[Security Audit|Audit Channel]] for #release_v1 and #OfflineFirst.
Duplicate [[architecture   specs]] and #RELEASE_V1 should deduplicate cleanly.
Inline code `[[Hidden Inline]] #hidden_inline` and double backticks `` `[[Hidden Nested]]` #nested_tag `` are ignored.
URLs like https://local.invalid/doc#anchor and numbers like #42 are ignored.

```rust
let sample_code = \"[[Inside Rust Fence]] #inside_fence\";
```

~~~markdown
[[Inside Tilde Fence]] #tilde_tag
~~~

Final note linking [[Kanban Plan]] under #milestones.";

        let parsed = parse_entry_markdown(sample);

        let link_names: Vec<&str> = parsed
            .backlinks
            .iter()
            .map(|b| b.target_name.as_str())
            .collect();
        assert_eq!(
            link_names,
            vec!["Architecture Specs", "Security Audit", "Kanban Plan"]
        );

        let link_norms: Vec<&str> = parsed
            .backlinks
            .iter()
            .map(|b| b.target_normalized.as_str())
            .collect();
        assert_eq!(
            link_norms,
            vec!["architecture specs", "security audit", "kanban plan"]
        );

        let topic_tags: Vec<&str> = parsed
            .topics
            .iter()
            .map(|t| t.display_tag.as_str())
            .collect();
        assert_eq!(topic_tags, vec!["release_v1", "OfflineFirst", "milestones"]);
    }
}
