use std::time::Instant;

use super::*;
use crate::model::handover::{Bar, Successor};
use crate::parts::layout::Form;
use crate::parts::missed;
use crate::parts::testing::{Bench, named};

#[test]
fn a_host_is_told_what_leaving_does_to_the_others() {
    let mut call = Call::live("t".into(), "Ana", false, Instant::now());
    assert_eq!(what_happens(&call), "", "a guest only leaves");
    call.is_host = true;
    assert!(what_happens(&call).contains("ends the call for everyone"));
    call.handover.persistent = true;
    assert!(what_happens(&call).contains("No one can take over"));
    call.handover.choices = vec![Successor {
        id: 1,
        name: "Bo".into(),
        bar: Bar::Good,
    }];
    assert_eq!(what_happens(&call), "The call goes on with the new host.");
}

#[test]
fn the_question_fits_a_thumb_and_is_in_hebrew() {
    for hebrew in [false, true] {
        missed::take();
        let call = Call::live("t".into(), "Ana", true, Instant::now());
        let mut bench = Bench::new(Form::Phone, hebrew);
        let asking = egui::Id::unique("mobile-leave");
        bench.ctx.data_mut(|data| data.insert_temp(asking, true));
        let found = bench.nodes(|ui| {
            confirmed_for(ui, &call);
        });
        named(&found, "Leaving ends the call for everyone.");
        let stay = named(&found, "Stay in call").rect;
        let leave = named(&found, "Leave call").rect;
        assert!(stay.height() >= 44.0 && leave.height() >= 44.0);
        assert_eq!(
            leave.left() > stay.left(),
            !hebrew,
            "the action is at the end"
        );
        assert!(missed::take().is_empty());
    }
}
