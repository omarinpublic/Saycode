use super::*;
use pretty_assertions::assert_eq;

#[test]
fn saycode_a_long_chat_shrinks_in_a_few_requests() {
    let mut items = 400;
    let sizes: Vec<usize> = (1..=MAX_REFUSALS)
        .map(|refused| {
            items -= leave_out(refused, items);
            items
        })
        .collect();
    assert_eq!(sizes, vec![399, 398, 299, 225, 169, 127, 96, 72]);
    assert_eq!(leave_out(/*refused*/ 5, /*items*/ 2), 1);
}
