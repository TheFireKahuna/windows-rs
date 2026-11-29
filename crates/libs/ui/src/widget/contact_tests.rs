use super::*;
use super::scalar_tests::{Rig, entry, press_at, slider_row};

/// Returns `report` carried by `contact` instead of the constructor's.
fn by(contact: u32, report: Report) -> Report {
    match report {
        Report::Pressed { target, buttons, mut sample, .. } => {
            sample.id = contact;
            Report::Pressed { target, contact, buttons, sample }
        }
        other => other,
    }
}

fn pressed(target: ControlId, contact: u32, x: f32) -> Report {
    by(contact, press_at(target, Point { x, y: 16.0 }))
}

fn moved(target: ControlId, contact: u32, x: f32) -> Report {
    let Report::Pressed { sample, .. } = pressed(target, contact, x) else {
        unreachable!("the constructor above builds exactly one variant")
    };
    Report::Moved { target, contact, sample }
}

fn released(target: ControlId, contact: u32, x: f32) -> Report {
    Report::Released { target, contact, at: Point { x, y: 16.0 } }
}

/// Returns every scalar `target` reported, rounded, with whether it committed.
fn scalars(out: &[Intent], target: ControlId) -> Vec<(f64, bool)> {
    out.iter()
        .filter(|i| i.target == target)
        .filter_map(|i| match i.what {
            What::Scalar { value, commit, .. } => Some(((value * 1e9).round() / 1e9, commit)),
            _ => None,
        })
        .collect()
}

/// Two horizontal sliders, one above the other, each 126 DIPs wide with 13-DIP gutters, so a
/// contact at `x` reads `(x - 13) / 100` of a range of -24 to 24 in steps of 4.8.
fn two_sliders(rig: &mut Rig) -> Result<(ControlId, ControlId)> {
    let (a, b) = (rig.ids.mint(), rig.ids.mint());
    let (thumb_a, thumb_b) = (rig.node()?, rig.node()?);
    rig.publish_hits(&[entry(a, 0.0, 0.0, 126.0, 32.0), entry(b, 0.0, 40.0, 126.0, 72.0)])?;
    let chrome = ChromeRow { flags: flag::SLIDE, ..ChromeRow::default() };
    rig.adopt(
        &[(a, chrome), (b, chrome)],
        &[(a, slider_row(thumb_a)), (b, slider_row(thumb_b))],
        &[],
    )?;
    Ok((a, b))
}

#[test]
fn native_two_contacts_on_two_controls_are_two_independent_gestures() -> Result<()> {
    let mut rig = Rig::new("two contacts")?;
    let (a, b) = two_sliders(&mut rig)?;
    let mut out = Vec::new();
    rig.tick(&[pressed(a, 1, 63.0), pressed(b, 2, 113.0)], &mut out)?;
    assert_eq!(scalars(&out, a), [(0.0, false)]);
    assert_eq!(scalars(&out, b), [(24.0, false)]);

    // The second contact landing did not take the first's grab: the first keeps carrying its
    // own control, and lifting the second commits only the second.
    out.clear();
    rig.tick(&[moved(a, 1, 13.0), released(b, 2, 113.0)], &mut out)?;
    assert_eq!(scalars(&out, a), [(-24.0, false)]);
    assert_eq!(scalars(&out, b), [(24.0, true)]);

    // Canceling the first puts its control back where that contact found it, the middle of the
    // range, and leaves the second's committed value alone.
    out.clear();
    rig.tick(&[Report::Canceled { target: a, contact: 1 }], &mut out)?;
    assert_eq!(scalars(&out, a), [(0.0, false)]);
    assert!(matches!(out.last().map(|i| (i.target, i.what)), Some((t, What::Canceled(_))) if t == a));
    assert!(scalars(&out, b).is_empty());
    Ok(())
}

#[test]
fn native_a_second_contact_on_a_held_control_joins_its_gesture_and_moves_nothing() -> Result<()> {
    let mut rig = Rig::new("joined contact")?;
    let (a, _) = two_sliders(&mut rig)?;
    let mut out = Vec::new();
    rig.tick(&[pressed(a, 1, 63.0)], &mut out)?;
    out.clear();
    // A second finger far along the same slider neither jumps the thumb nor drives it.
    rig.tick(&[pressed(a, 2, 113.0), moved(a, 2, 103.0)], &mut out)?;
    assert!(scalars(&out, a).is_empty());
    // The leader still drives, and its release commits; the joined contact's own release then
    // raises nothing at all.
    rig.tick(&[moved(a, 1, 33.0), released(a, 1, 33.0)], &mut out)?;
    assert_eq!(scalars(&out, a).last(), Some(&(-14.4, true)));
    out.clear();
    rig.tick(&[released(a, 2, 103.0)], &mut out)?;
    assert!(out.is_empty());
    Ok(())
}

#[test]
fn native_losing_the_window_cancels_every_held_contact() -> Result<()> {
    let mut rig = Rig::new("capture lost")?;
    let (a, b) = two_sliders(&mut rig)?;
    let mut out = Vec::new();
    rig.tick(&[pressed(a, 1, 13.0), pressed(b, 2, 113.0)], &mut out)?;
    out.clear();
    rig.tick(&[Report::CaptureLost], &mut out)?;
    // Both put back to where their contacts found them, neither committed.
    assert_eq!(scalars(&out, a), [(0.0, false)]);
    assert_eq!(scalars(&out, b), [(0.0, false)]);
    let canceled = out.iter().filter(|i| matches!(i.what, What::Canceled(_))).count();
    assert_eq!(canceled, 2);
    // Their releases, arriving late, are about contacts that no longer exist.
    out.clear();
    rig.tick(&[released(a, 1, 13.0), released(b, 2, 113.0)], &mut out)?;
    assert!(out.is_empty());
    Ok(())
}

#[test]
fn native_a_knob_and_a_vertical_slider_step_on_the_rotated_wheel() -> Result<()> {
    let mut rig = Rig::new("valued wheel")?;
    let thumb = rig.node()?;
    let id = rig.ids.mint();
    let mut hit = entry(id, 0.0, 0.0, 126.0, 32.0);
    hit.flags = hit.flags | HitFlags::WHEEL;
    rig.publish_hits(&[hit])?;
    let row = slider_row(thumb);
    let rotate = |notches| Report::Wheel { target: id, axis: WheelAxis::Rotate, notches };
    let tilt = |notches| Report::Wheel { target: id, axis: WheelAxis::Tilt, notches };
    for flags in [flag::TURN, flag::SLIDE | flag::VERTICAL] {
        rig.adopt(&[(id, ChromeRow { flags, ..ChromeRow::default() })], &[(id, row)], &[])?;
        let mut out = Vec::new();
        // Away from the user is more, one step a detent, moved and committed as one gesture.
        rig.tick(&[rotate(1.0)], &mut out)?;
        assert_eq!(scalars(&out, id).last(), Some(&(4.8, true)));
        assert_eq!(scalars(&out, id).iter().filter(|(_, commit)| *commit).count(), 1);
        assert!(!out.iter().any(|i| matches!(i.what, What::Wheel { .. })));
        // Partial notches from a high-resolution wheel add up to one step a detent rather than
        // each rounding back to where it started: four of a quarter make one step.
        out.clear();
        rig.tick(&[rotate(-0.25)], &mut out)?;
        assert!(scalars(&out, id).is_empty());
        for _ in 0..3 {
            rig.tick(&[rotate(-0.25)], &mut out)?;
        }
        assert_eq!(scalars(&out, id).iter().filter(|(_, commit)| *commit).count(), 1);
        assert_eq!(scalars(&out, id).last(), Some(&(0.0, true)));
        // A detent the system reports a little short of one is still one, whichever way after
        // the other.
        out.clear();
        rig.tick(&[rotate(-1.02), rotate(0.98)], &mut out)?;
        assert_eq!(scalars(&out, id).iter().filter(|(_, commit)| *commit).map(|(v, _)| *v).collect::<Vec<_>>(), [-4.8, 0.0]);
        // Turning back discards the part of a detent kept from the other way.
        out.clear();
        rig.tick(&[rotate(1.0)], &mut out)?;
        assert_eq!(scalars(&out, id).last(), Some(&(4.8, true)));
        rig.tick(&[rotate(-1.0)], &mut out)?;
        assert_eq!(scalars(&out, id).last(), Some(&(0.0, true)));
        // The tilted wheel runs across them, and is not theirs.
        out.clear();
        rig.tick(&[tilt(1.0)], &mut out)?;
        assert!(scalars(&out, id).is_empty());
    }
    // A disabled one takes neither.
    rig.adopt(&[(id, ChromeRow { flags: flag::TURN | flag::DISABLED, ..ChromeRow::default() })], &[], &[])?;
    let mut out = Vec::new();
    rig.tick(&[rotate(1.0)], &mut out)?;
    assert!(scalars(&out, id).is_empty());
    Ok(())
}
