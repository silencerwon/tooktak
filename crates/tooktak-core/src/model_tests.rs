use super::*;
use Status::*;

#[test]
fn transition_follows_the_data_model_table() {
    use CompletedEffect as C;
    use OrderEffect as O;
    let cases = [
        (Todo, Doing, O::Keep, C::Keep),
        (Inbox, Done, O::Clear, C::Set),
        (Doing, Cancelled, O::Clear, C::Keep),
        (Done, Todo, O::MoveToEnd, C::Clear),
        (Cancelled, Inbox, O::MoveToEnd, C::Keep),
        (Done, Cancelled, O::Clear, C::Clear),
        (Cancelled, Done, O::Clear, C::Set),
        (Todo, Todo, O::Keep, C::Keep),
        (Done, Done, O::Keep, C::Keep),
    ];
    for (from, to, order, completed) in cases {
        assert_eq!(
            transition(from, to),
            (order, completed),
            "{from:?} -> {to:?}"
        );
    }
}
