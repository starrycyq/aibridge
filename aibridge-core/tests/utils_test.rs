use aibridge_core::agents::utils::merge_tags;

// ─── Bug 1: base 内部重复未被去重 ───────────────────────────────

#[test]
fn merge_tags_duplicates_within_base_are_removed() {
    // Bug: base 含 "a","b","a"，结果应去重为 ["a","b","c"]，
    //       但代码原样保留 base 的重复，实际返回 ["a","b","a","c"]
    let base = vec!["a".to_string(), "b".to_string(), "a".to_string()];
    let additional = vec!["c".to_string()];
    let result = merge_tags(base, additional);
    let expected = vec!["a".to_string(), "b".to_string(), "c".to_string()];
    assert_eq!(result, expected, "base 内部重复应被去除");
}

#[test]
fn merge_tags_duplicates_within_base_with_empty_additional() {
    // Bug: additional 为空时直接返回 base 副本，重复保留
    let base = vec!["x".to_string(), "y".to_string(), "x".to_string()];
    let additional: Vec<String> = vec![];
    let result = merge_tags(base, additional);
    let expected = vec!["x".to_string(), "y".to_string()];
    assert_eq!(result, expected, "base 重复在 additional 为空时也应去重");
}

// ─── 边界: 两个空向量 ────────────────────────────────────────────

#[test]
fn merge_tags_both_empty_returns_empty() {
    let base: Vec<String> = vec![];
    let additional: Vec<String> = vec![];
    let result = merge_tags(base, additional);
    assert_eq!(result, Vec::<String>::new());
}

// ─── 边界: base 为空，additional 自身含重复 ─────────────────────

#[test]
fn merge_tags_empty_base_additional_deduped() {
    // 代码逻辑正确：additional 逐条加入时 contains 会拦截重复
    let base: Vec<String> = vec![];
    let additional = vec!["tag1".to_string(), "tag2".to_string(), "tag1".to_string()];
    let result = merge_tags(base, additional);
    let expected = vec!["tag1".to_string(), "tag2".to_string()];
    assert_eq!(result, expected);
}

// ─── 边界: base 非空，additional 为空 ───────────────────────────

#[test]
fn merge_tags_non_empty_base_empty_additional() {
    // 无重复时，结果应等于 base（顺序不变）
    let base = vec!["alpha".to_string(), "beta".to_string()];
    let additional: Vec<String> = vec![];
    let result = merge_tags(base, additional);
    let expected = vec!["alpha".to_string(), "beta".to_string()];
    assert_eq!(result, expected);
}

// ─── 正常: base 与 additional 有交集 ────────────────────────────

#[test]
fn merge_tags_overlap_between_base_and_additional() {
    // "shared" 同时出现在两边，结果中只出现一次
    let base = vec!["shared".to_string(), "only_base".to_string()];
    let additional = vec!["shared".to_string(), "only_add".to_string()];
    let result = merge_tags(base, additional);
    let expected = vec![
        "shared".to_string(),
        "only_base".to_string(),
        "only_add".to_string(),
    ];
    assert_eq!(result, expected);
}

// ─── 正常: 完全无交集 ────────────────────────────────────────────

#[test]
fn merge_tags_no_overlap() {
    let base = vec!["a".to_string(), "b".to_string()];
    let additional = vec!["c".to_string(), "d".to_string()];
    let result = merge_tags(base, additional);
    let expected = vec![
        "a".to_string(),
        "b".to_string(),
        "c".to_string(),
        "d".to_string(),
    ];
    assert_eq!(result, expected);
}

// ─── 边界: 单元素 ────────────────────────────────────────────────

#[test]
fn merge_tags_single_element_no_duplicate() {
    let base = vec!["solo".to_string()];
    let additional = vec!["other".to_string()];
    let result = merge_tags(base, additional);
    let expected = vec!["solo".to_string(), "other".to_string()];
    assert_eq!(result, expected);
}

// ─── 边界: 相同单元素在 base 和 additional 中 ───────────────────

#[test]
fn merge_tags_same_single_element_both_sides() {
    let base = vec!["same".to_string()];
    let additional = vec!["same".to_string()];
    let result = merge_tags(base, additional);
    let expected = vec!["same".to_string()];
    assert_eq!(result, expected, "相同标签不应出现两次");
}

// ─── 边界: 包含空字符串作为 tag ─────────────────────────────────

#[test]
fn merge_tags_empty_string_tag() {
    // 空字符串也是合法 tag，去重逻辑应一致
    let base = vec!["".to_string(), "a".to_string()];
    let additional = vec!["".to_string(), "b".to_string()];
    let result = merge_tags(base, additional);
    let expected = vec!["".to_string(), "a".to_string(), "b".to_string()];
    assert_eq!(result, expected);
}

// ─── 边界: 大量重复压力（确认 base 重复不会被静默保留）──────────

#[test]
fn merge_tags_many_duplicates_stable() {
    // 1000 个 "x" 在 base 中 + 1000 个 "x" 在 additional 中
    // 期望：结果只有 1 个 "x"（Bug 1 再现：base 的 1000 个 "x" 原样保留）
    let base = vec!["x".to_string(); 1000];
    let additional = vec!["x".to_string(); 1000];
    let result = merge_tags(base, additional);
    let expected_count: i64 = 1;
    let actual_count = result.iter().filter(|t| t.as_str() == "x").count() as i64;
    assert_eq!(
        actual_count, expected_count,
        "1000 个重复 tag 合并后应只剩 1 个，实际 {} 个",
        actual_count
    );
}
