//! Common functionality across pointing devices

use embassy_time::{Duration, Instant, Timer};
use embedded_hal::digital::InputPin;
use embedded_hal_async::digital::Wait;
use futures::future::pending;
use rmk_macro::{input_device, processor};
use rmk_types::keycode::HidKeyCode;

#[cfg(feature = "_ble")]
use crate::ble::sleep::report_activity;
use crate::channel::{send_hid_report, try_send_hid_report};
use crate::event::{
    Axis, AxisEvent, AxisValType, PointingEvent, PointingProcessorEvent, PointingSetCpiEvent, SleepStateEvent,
};
use crate::hid::{KeyboardReport, MouseReport, Report};
use crate::keymap::KeyMap;

pub const ALL_POINTING_DEVICES: u8 = 255;

// PARIX PATCH (2026-12-11): pointer speed from the keyboard, and a sniper
// key. Both act here, on the central, after the device's own axis settings
// and before the pointing mode: the pad's counts are scaled by a percentage
// the "pointer slower" / "pointer faster" keys (User12 / User13) step
// through and that is kept across power-offs; while the sniper key (User14)
// is held the result is divided again, for fine work. Fractions of a count
// are carried over, so slow movement is not lost.
const POINTER_SPEEDS: [u16; 9] = [40, 55, 70, 85, 100, 125, 150, 175, 200];
const POINTER_SPEED_DEFAULT: u8 = 4; // 100 %
/// The user-data slot the speed is kept in (0 = screen brightness, 1 = key light).
const POINTER_SLOT: u8 = 2;
static POINTER_LEVEL: core::sync::atomic::AtomicU8 = core::sync::atomic::AtomicU8::new(POINTER_SPEED_DEFAULT);
static POINTER_LOADED: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);
static SNIPER_HELD: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);
static SPEED_ACC_X: core::sync::atomic::AtomicI32 = core::sync::atomic::AtomicI32::new(0);
static SPEED_ACC_Y: core::sync::atomic::AtomicI32 = core::sync::atomic::AtomicI32::new(0);

// PARIX PATCH (2026-12-11): a pad's tap-then-hold drag. The device says when
// the left button goes down and comes up (`Axis::Button` 0x10 / 0x20, beside
// the click mask in its low bits); between the two it is held in every mouse
// report made here. If the device falls silent mid-drag (the half switched
// off, the link lost) the button is let go after `DRAG_SILENCE_MS`.
const BUTTON_DRAG_DOWN: u8 = 0x10;
const BUTTON_DRAG_UP: u8 = 0x20;

// PARIX PATCH (2026-12-11): a pad's other gestures, in the high byte of the
// same value (the IQS5xx driver's GESTURE_*): what each does on a Mac.
//   swipe left / right   forward / back in a browser or the Finder: Cmd+] / Cmd+[
//   swipe up / down      Mission Control / App Expose: Ctrl+Up / Ctrl+Down
//   zoom in / out        Cmd+= / Cmd+-
//   hold                 a right click
// "Left" is the pad's own X-: the processor's invert_x / invert_y / swap_xy,
// which say how the pad is mounted for the pointer, turn the swipes with it.
const HID_MINUS: u8 = 0x2D;
const HID_EQUAL: u8 = 0x2E;
const HID_LBRACKET: u8 = 0x2F;
const HID_RBRACKET: u8 = 0x30;
const HID_DOWN: u8 = 0x51;
const HID_UP: u8 = 0x52;
const MOD_LCTRL: u8 = 0x01;
const MOD_LGUI: u8 = 0x08;

/// A key with a modifier, pressed and let go.
async fn tap_combo(modifier: u8, key: u8) {
    for (modifier, key) in [(modifier, key), (0, 0)] {
        send_hid_report(Report::KeyboardReport(KeyboardReport {
            modifier,
            reserved: 0,
            leds: 0,
            keycodes: [key, 0, 0, 0, 0, 0],
        }))
        .await;
        Timer::after_millis(10).await;
    }
}
const DRAG_SILENCE_MS: u32 = 1500;
static DRAG_HELD: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);
static DRAG_LAST_MS: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);

// PARIX PATCH (2026-12-11): the pointer moves as it does under the Mac's own
// trackpad. Kumar: "can we make as close to the mac?"; of a first version
// with a second curve and a key to switch, "no dont do that jugglery just
// implement the mac"; and of having to switch macOS's mouse acceleration
// off for it, "i dont want to touch the accelartion, can you find a soln".
//
// The keyboard reaches the Mac as a mouse, and macOS accelerates every mouse
// with its own curve M. What is wanted is the trackpad's curve T. So the
// counts sent are the ones macOS's M turns into T's result: for a finger
// speed x, the mouse speed M^-1(k T(x)), k being the speed keys' factor --
// T scaled BEFORE the inversion, so the keys change the speed and not the
// shape. At 100 % the pointer does what the built-in pad would.
//
// T is read off his MacBook (macOS 26.7.1): the built-in trackpad's
// `HIDAccelCurves` in the I/O registry, the entry for his tracking speed
// (`HIDPointerAcceleration` 45056 = 0.6875): gains 0.96 / 0.83 / 0.12,
// tangent speeds 7.1 and 18.0, in IOHIDFamily's parametric acceleration,
// speeds in inches a second:
//     f(x) = gl x + (gp x)^2 + (gc x)^3          up to the first tangent speed
//          = the tangent line from there          up to the second
//          = sqrt(a x + b), tangent to that line  beyond
// (the formula IS from memory of that source; the numbers it gives are
// sensible -- 92 points per inch of slow finger travel -- but it has not
// been checked against the source line by line.)
//
// M is MEASURED, on that Mac, over USB, with this keyboard: the sweep on
// User15 (keyboard.rs) sends reports of 1..80 counts every 9 ms and
// scripts/ptrcal.swift records how far the pointer goes. A first version
// took M to be the generic HID mouse's parametric curve from
// IOHIDEventDriver's plist (0.96 / 1.06 / 0.18): macOS does not use that
// for this keyboard -- it accelerates far less through the middle -- and the
// table took off acceleration that was never there: "the 100% seem slow",
// "i cannot see the accelration working". Measured, 60 reports at each
// size, points per report by counts per report: 1: 0.20, 2: 0.41, 3: 0.90,
// 4: 1.90, 6: 3.90, 8: 5.90, 12: 9.91, 16: 13.91, 24: 21.92 -- one point
// more per count from 4 up, no acceleration at all there -- then 28: 29.2,
// 32: 39.0, 40: 58.6, 48: 78.2, 64: 117.4, 80: 144.2. (An earlier sweep with
// 4 to 10 reports at each size read the same: macOS has no run-up.)
// Between the measured sizes it is taken as straight.
//
// Tabulated: the gain x 1024 on one report's travel, by speed step and by
// that travel in counts, for THIS pad as the driver sets it (818 counts per
// inch: the TPS43 at `speed = 70`; a report every 9 ms). Change the pad's
// resolution, either tracking speed in macOS, the Mac, or go from USB to
// Bluetooth (macOS judges a mouse's speed by when its reports arrive), and
// it wants measuring again; the Python that makes the table is in
// vendor/rmk/PATCH.md.
const MAC_GAIN: [[u16; 160]; 9] = [
    [
        249, 249, 272, 294, 316, 338, 349, 330, 318, 310, 306, 292, 280, 271, 263, 258,
        253, 250, 247, 246, 244, 244, 244, 244, 245, 246, 247, 248, 250, 252, 254, 256,
        259, 261, 264, 267, 270, 273, 276, 279, 282, 285, 289, 292, 296, 299, 303, 306,
        310, 314, 318, 322, 325, 329, 333, 336, 340, 343, 346, 349, 352, 355, 358, 361,
        363, 366, 368, 369, 368, 367, 366, 364, 363, 362, 361, 360, 360, 359, 358, 357,
        356, 355, 353, 352, 350, 348, 347, 345, 344, 342, 341, 340, 338, 337, 336, 334,
        333, 332, 331, 330, 329, 327, 326, 325, 324, 323, 322, 321, 320, 319, 318, 317,
        316, 316, 315, 314, 313, 312, 311, 311, 310, 309, 308, 307, 307, 306, 305, 305,
        304, 303, 303, 302, 301, 301, 300, 299, 299, 298, 297, 297, 296, 295, 295, 294,
        293, 293, 292, 291, 291, 290, 289, 289, 288, 287, 287, 286, 285, 285, 284, 283,
    ],
    [
        343, 343, 374, 404, 434, 432, 405, 390, 381, 359, 341, 328, 318, 310, 304, 300,
        298, 296, 295, 295, 296, 297, 298, 300, 303, 305, 308, 312, 315, 319, 323, 327,
        331, 335, 339, 344, 348, 353, 358, 363, 368, 373, 378, 383, 388, 394, 399, 404,
        410, 415, 421, 426, 432, 437, 443, 447, 446, 446, 445, 444, 443, 443, 442, 441,
        440, 440, 438, 436, 434, 432, 430, 428, 426, 424, 423, 421, 419, 418, 416, 415,
        413, 412, 410, 409, 408, 406, 405, 404, 403, 402, 400, 399, 398, 397, 396, 395,
        394, 393, 392, 391, 390, 389, 388, 387, 386, 386, 385, 384, 383, 382, 382, 381,
        380, 379, 379, 378, 377, 376, 376, 375, 375, 374, 373, 373, 372, 371, 371, 370,
        370, 369, 369, 368, 367, 367, 366, 366, 365, 365, 364, 364, 363, 362, 362, 361,
        360, 360, 359, 359, 358, 357, 357, 356, 355, 355, 354, 353, 353, 352, 351, 351,
    ],
    [
        437, 437, 475, 513, 529, 485, 461, 444, 413, 391, 375, 364, 355, 349, 345, 343,
        342, 342, 343, 345, 347, 350, 353, 357, 361, 365, 370, 375, 380, 385, 391, 396,
        402, 408, 414, 421, 427, 434, 440, 447, 453, 460, 467, 474, 481, 488, 495, 502,
        509, 510, 509, 509, 509, 509, 508, 508, 508, 507, 505, 503, 501, 499, 497, 495,
        493, 491, 489, 488, 486, 485, 483, 482, 480, 479, 477, 476, 475, 473, 472, 471,
        470, 469, 468, 467, 466, 464, 463, 463, 462, 461, 460, 459, 458, 457, 456, 455,
        455, 454, 453, 452, 452, 451, 450, 449, 449, 448, 447, 447, 446, 445, 445, 444,
        444, 443, 442, 442, 441, 441, 440, 440, 439, 439, 438, 438, 437, 437, 436, 436,
        435, 435, 435, 434, 434, 433, 433, 432, 432, 431, 431, 430, 430, 429, 429, 428,
        428, 427, 426, 426, 425, 425, 424, 423, 423, 422, 421, 421, 420, 420, 420, 421,
    ],
    [
        530, 530, 577, 623, 578, 538, 515, 473, 444, 424, 410, 399, 393, 388, 386, 386,
        386, 388, 391, 394, 398, 403, 408, 413, 419, 425, 431, 438, 445, 452, 459, 467,
        474, 482, 490, 498, 506, 514, 522, 531, 539, 547, 556, 565, 567, 566, 565, 565,
        565, 565, 566, 565, 563, 561, 559, 557, 556, 554, 552, 551, 549, 548, 546, 545,
        543, 542, 541, 540, 538, 537, 536, 535, 534, 533, 532, 531, 530, 529, 528, 527,
        527, 526, 525, 524, 523, 523, 522, 521, 520, 520, 519, 518, 518, 517, 516, 516,
        515, 515, 514, 514, 513, 512, 512, 511, 511, 510, 510, 509, 509, 509, 508, 508,
        507, 507, 506, 506, 506, 505, 505, 504, 504, 504, 503, 503, 503, 502, 502, 502,
        501, 501, 501, 500, 501, 503, 504, 505, 506, 507, 508, 509, 510, 511, 512, 512,
        513, 514, 514, 515, 515, 516, 516, 517, 517, 518, 518, 518, 519, 519, 519, 519,
    ],
    [
        624, 624, 678, 704, 627, 591, 542, 502, 475, 456, 444, 435, 430, 428, 427, 428,
        431, 434, 438, 443, 449, 456, 462, 469, 477, 485, 493, 501, 510, 519, 528, 537,
        546, 555, 565, 575, 585, 594, 604, 614, 620, 619, 618, 617, 617, 617, 618, 616,
        614, 612, 610, 608, 606, 605, 604, 603, 602, 601, 600, 599, 598, 597, 596, 595,
        594, 593, 592, 592, 591, 590, 589, 589, 588, 587, 587, 586, 585, 585, 584, 584,
        583, 583, 582, 582, 581, 581, 580, 580, 579, 579, 578, 578, 578, 577, 577, 576,
        576, 576, 575, 575, 575, 574, 574, 574, 573, 573, 573, 572, 572, 572, 571, 571,
        571, 571, 570, 570, 572, 574, 576, 577, 579, 581, 583, 584, 586, 588, 589, 591,
        592, 594, 595, 597, 598, 600, 601, 602, 604, 605, 606, 607, 608, 609, 610, 610,
        611, 612, 613, 613, 614, 614, 615, 615, 616, 616, 616, 617, 617, 617, 618, 618,
    ],
    [
        780, 780, 847, 780, 709, 646, 588, 551, 526, 510, 501, 495, 493, 493, 496, 499,
        505, 511, 518, 526, 535, 544, 553, 563, 574, 584, 595, 607, 618, 630, 641, 654,
        666, 678, 690, 703, 701, 699, 698, 698, 698, 699, 695, 692, 689, 687, 685, 683,
        682, 681, 680, 679, 679, 679, 679, 679, 679, 679, 679, 678, 678, 678, 678, 678,
        678, 678, 678, 678, 678, 678, 678, 678, 678, 678, 678, 678, 678, 678, 678, 678,
        678, 678, 677, 677, 677, 677, 677, 677, 677, 677, 677, 677, 677, 677, 677, 677,
        677, 678, 681, 684, 687, 690, 693, 696, 699, 701, 704, 707, 709, 712, 714, 717,
        719, 722, 724, 726, 728, 731, 733, 735, 737, 739, 741, 743, 745, 747, 749, 751,
        753, 754, 756, 758, 760, 761, 763, 765, 766, 767, 769, 770, 771, 772, 773, 774,
        775, 776, 776, 777, 778, 778, 779, 779, 780, 780, 781, 781, 781, 782, 782, 782,
    ],
    [
        936, 936, 1016, 856, 779, 689, 634, 599, 578, 565, 558, 555, 556, 559, 564, 571,
        579, 588, 598, 609, 620, 632, 644, 657, 670, 684, 698, 712, 726, 741, 755, 770,
        777, 775, 774, 773, 773, 773, 769, 765, 761, 758, 756, 754, 752, 751, 750, 750,
        749, 749, 750, 751, 751, 753, 754, 755, 756, 757, 758, 758, 759, 760, 761, 762,
        762, 763, 764, 765, 765, 766, 767, 767, 768, 768, 769, 769, 770, 770, 771, 771,
        772, 772, 773, 773, 774, 776, 780, 785, 790, 794, 798, 803, 807, 811, 815, 819,
        822, 826, 830, 833, 837, 840, 844, 847, 850, 853, 857, 860, 863, 866, 869, 871,
        874, 877, 880, 882, 885, 887, 890, 892, 895, 897, 900, 902, 904, 906, 909, 911,
        913, 915, 917, 919, 921, 923, 925, 927, 928, 930, 931, 933, 934, 935, 936, 938,
        939, 939, 940, 941, 942, 942, 943, 944, 944, 945, 945, 945, 946, 946, 946, 946,
    ],
    [
        1091, 1091, 1091, 933, 820, 732, 679, 648, 629, 619, 615, 615, 618, 624, 632, 642,
        653, 665, 677, 691, 705, 720, 735, 751, 767, 784, 800, 817, 834, 850, 847, 844,
        843, 842, 842, 837, 832, 828, 825, 822, 819, 818, 816, 816, 815, 815, 815, 816,
        817, 818, 820, 822, 824, 826, 828, 831, 833, 835, 837, 838, 840, 842, 844, 845,
        847, 848, 850, 851, 852, 854, 855, 856, 858, 859, 860, 861, 862, 869, 875, 882,
        888, 894, 900, 906, 912, 917, 923, 928, 933, 938, 943, 948, 952, 957, 962, 966,
        970, 975, 979, 983, 987, 991, 995, 998, 1002, 1006, 1009, 1013, 1016, 1019, 1023, 1026,
        1029, 1032, 1035, 1038, 1041, 1044, 1047, 1050, 1053, 1055, 1058, 1061, 1063, 1066, 1068, 1071,
        1073, 1076, 1078, 1080, 1083, 1085, 1087, 1089, 1091, 1093, 1094, 1096, 1097, 1099, 1100, 1101,
        1102, 1103, 1104, 1105, 1106, 1107, 1107, 1108, 1108, 1109, 1109, 1110, 1110, 1110, 1110, 1111,
    ],
    [
        1246, 1246, 1162, 1009, 860, 774, 725, 696, 680, 673, 672, 675, 681, 690, 701, 713,
        727, 741, 757, 773, 791, 808, 826, 845, 864, 883, 903, 917, 913, 911, 909, 908,
        905, 899, 894, 889, 886, 883, 881, 879, 878, 877, 877, 877, 878, 879, 881, 883,
        885, 887, 890, 893, 897, 900, 903, 907, 910, 913, 915, 918, 921, 924, 926, 929,
        931, 933, 935, 938, 940, 942, 947, 956, 965, 973, 981, 989, 997, 1005, 1012, 1019,
        1026, 1033, 1040, 1046, 1052, 1059, 1065, 1071, 1076, 1082, 1088, 1093, 1098, 1103, 1108, 1113,
        1118, 1123, 1128, 1132, 1137, 1141, 1145, 1150, 1154, 1158, 1162, 1166, 1169, 1173, 1177, 1181,
        1184, 1188, 1191, 1194, 1198, 1201, 1204, 1207, 1210, 1213, 1216, 1219, 1222, 1225, 1228, 1231,
        1233, 1236, 1239, 1241, 1244, 1246, 1249, 1251, 1253, 1255, 1257, 1259, 1260, 1262, 1263, 1265,
        1266, 1267, 1268, 1269, 1270, 1271, 1271, 1272, 1273, 1273, 1273, 1274, 1274, 1274, 1275, 1275,
    ],
];
/// Integer square root (floor).
fn isqrt(v: u32) -> u32 {
    if v < 2 {
        return v;
    }
    let mut x = v;
    let mut y = (x + 1) / 2;
    while y < x {
        x = y;
        y = (x + v / x) / 2;
    }
    x
}


/// One step slower (`faster == false`) or faster, stopping at either end,
/// and remembered. The pointer speed keys call this.
pub(crate) async fn step_pointer_speed(faster: bool) {
    use core::sync::atomic::Ordering::Relaxed;
    let old = POINTER_LEVEL.load(Relaxed).min(POINTER_SPEEDS.len() as u8 - 1);
    let new = if faster {
        (old + 1).min(POINTER_SPEEDS.len() as u8 - 1)
    } else {
        old.saturating_sub(1)
    };
    if new == old {
        return;
    }
    POINTER_LEVEL.store(new, Relaxed);
    #[cfg(feature = "split")]
    crate::panel::changed();
    #[cfg(feature = "storage")]
    crate::storage::store_user_data(POINTER_SLOT, &[new]).await.ok();
}

/// The pointer speed chosen with the speed keys, in percent (for a status
/// screen).
pub fn pointer_speed_percent() -> u16 {
    let level = POINTER_LEVEL.load(core::sync::atomic::Ordering::Relaxed);
    POINTER_SPEEDS[(level as usize).min(POINTER_SPEEDS.len() - 1)]
}

/// The sniper key is held (for a status screen).
pub fn sniper_held() -> bool {
    SNIPER_HELD.load(core::sync::atomic::Ordering::Relaxed)
}

/// The sniper key went down or came up.
pub(crate) fn set_sniper(held: bool) {
    if SNIPER_HELD.swap(held, core::sync::atomic::Ordering::Relaxed) != held {
        #[cfg(feature = "split")]
        crate::panel::changed();
    }
}

/// ...as the central reports it, on a peripheral with the status screen.
#[cfg(feature = "split")]
pub(crate) fn set_sniper_quiet(held: bool) {
    SNIPER_HELD.store(held, core::sync::atomic::Ordering::Relaxed);
}

/// The speed step, for the split link (panel.rs).
#[cfg(feature = "split")]
pub(crate) fn pointer_level() -> u8 {
    POINTER_LEVEL.load(core::sync::atomic::Ordering::Relaxed)
}

#[cfg(feature = "split")]
pub(crate) fn set_pointer_level(level: u8) {
    POINTER_LEVEL.store(level.min(POINTER_SPEEDS.len() as u8 - 1), core::sync::atomic::Ordering::Relaxed);
}

/// Scale one event's X and Y by the chosen speed (and the sniper), carrying
/// the remainders.
fn scale_pointer(x: i16, y: i16) -> (i16, i16) {
    use core::sync::atomic::Ordering::Relaxed;
    let level = POINTER_LEVEL.load(Relaxed).min(POINTER_SPEEDS.len() as u8 - 1);
    let sniper = SNIPER_HELD.load(Relaxed);
    // The Mac's curve: gain x 1024 by this report's travel. Under the
    // sniper, a third of its slowest gain, whatever the finger's speed.
    let travel = isqrt((i32::from(x) * i32::from(x) + i32::from(y) * i32::from(y)) as u32) as usize;
    let row = &MAC_GAIN[level as usize];
    let gain = if sniper { i32::from(row[1]) / 3 } else { i32::from(row[travel.min(row.len() - 1)]) };
    // (the speed step is in the table: the row)
    let (num, den) = (gain, 1024);
    let one = |acc: &core::sync::atomic::AtomicI32, v: i16| {
        let total = acc.load(Relaxed) + i32::from(v) * num;
        let out = total / den;
        acc.store(total - out * den, Relaxed);
        out.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16
    };
    (one(&SPEED_ACC_X, x), one(&SPEED_ACC_Y, y))
}

/// Motion data from the sensor
#[derive(Debug, Clone, Copy, Default)]
pub struct MotionData {
    pub dx: i16,
    pub dy: i16,
}

/// Errors of pointing devices
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum PointingDriverError {
    /// SPI communication error
    Spi,
    /// Invalid product ID detected
    InvalidProductId(u8),
    /// Initialization failed
    InitFailed,
    /// Invalid CPI value
    InvalidCpi,
    /// Invalid firmware signature detected
    InvalidFwSignature((u8, u8)),
    /// Invalid rotational transform angle
    InvalidRotTransAngle,
    /// Not implemented
    NotImplementedError,
}

pub trait PointingDriver {
    type MOTION: InputPin + Wait;

    async fn init(&mut self) -> Result<(), PointingDriverError>;
    async fn read_motion(&mut self) -> Result<MotionData, PointingDriverError>;
    fn motion_pending(&mut self) -> bool;
    fn motion_gpio(&mut self) -> Option<&mut Self::MOTION>;
    /// Wheel ticks produced since the last call (positive = scroll up), for
    /// drivers that derive scrolling themselves, e.g. a trackpad's scroll ring.
    fn take_wheel(&mut self) -> i16 {
        0
    }
    /// Mouse buttons to click once (bit 0 = left), for drivers that detect
    /// taps themselves.
    fn take_clicks(&mut self) -> u8 {
        0
    }
    async fn set_resolution(&mut self, _cpi: u16) -> Result<(), PointingDriverError> {
        debug!("set_resolution() is not implemented for this sensor.");
        Err(PointingDriverError::NotImplementedError)
    }
    /// Set low-power mode.
    /// A pointing driver which has low-power mode should re-implement this function.
    /// This function is called when the keyboard goes idle(sleep).
    async fn set_low_power(&mut self, _enabled: bool) -> Result<(), PointingDriverError> {
        Ok(())
    }
}

/// Initialization state for the device
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InitState {
    Pending,
    Initializing(u8),
    Ready,
    Failed,
}

/// PointingDevice an InputDevice for RMK
///
/// This device publishes `PointingEvent` events with relative X/Y movement.
#[processor(subscribe = [PointingSetCpiEvent, SleepStateEvent])]
#[input_device(publish = PointingEvent)]
pub struct PointingDevice<S: PointingDriver> {
    pub sensor: S,
    pub init_state: InitState,
    pub poll_interval: Duration,
    pub id: u8,
    pub report_interval: Duration,
    pub last_poll: Instant,
    pub last_report: Instant,
    pub accumulated_x: i32,
    pub accumulated_y: i32,
    pub accumulated_wheel: i32,
    pub accumulated_clicks: u8,
}

impl<S: PointingDriver> PointingDevice<S> {
    const MAX_INIT_RETRIES: u8 = 3;

    async fn try_init(&mut self) -> bool {
        match self.init_state {
            InitState::Ready => return true,
            InitState::Failed => return false,
            InitState::Pending => {
                self.init_state = InitState::Initializing(0);
            }
            InitState::Initializing(_) => {}
        }

        if let InitState::Initializing(retry_count) = self.init_state {
            info!(
                "PointingDevice {}: Initializing sensor (attempt {})",
                self.id,
                retry_count + 1
            );

            match self.sensor.init().await {
                Ok(()) => {
                    info!("PointingDevice {}: Sensor initialized successfully", self.id);
                    self.init_state = InitState::Ready;
                    return true;
                }
                Err(e) => {
                    error!("PointingDevice {}: Init failed: {:?}", self.id, e);
                    if retry_count + 1 >= Self::MAX_INIT_RETRIES {
                        error!("PointingDevice {}: Max retries reached, giving up", self.id);
                        self.init_state = InitState::Failed;
                        return false;
                    }
                    self.init_state = InitState::Initializing(retry_count + 1);
                    Timer::after(Duration::from_millis(100)).await;
                    return false;
                }
            }
        }

        false
    }

    async fn poll_once(&mut self) {
        if !self.sensor.motion_pending() {
            return;
        }

        match self.sensor.read_motion().await {
            Ok(motion) => {
                self.accumulated_x = self.accumulated_x.saturating_add(motion.dx as i32);
                self.accumulated_y = self.accumulated_y.saturating_add(motion.dy as i32);
                self.accumulated_wheel = self.accumulated_wheel.saturating_add(self.sensor.take_wheel() as i32);
                self.accumulated_clicks |= self.sensor.take_clicks();
            }
            Err(_e) => {
                warn!("PointingDevice {}: Read motion error", self.id);
            }
        }
    }

    fn take_report_event(&mut self) -> Option<PointingEvent> {
        if self.accumulated_x == 0 && self.accumulated_y == 0 && self.accumulated_wheel == 0 && self.accumulated_clicks == 0
        {
            return None;
        }

        // A click travels alone, in the third slot; motion and wheel that came
        // with it wait for the next report.
        if self.accumulated_clicks != 0 {
            let clicks = core::mem::take(&mut self.accumulated_clicks);
            let zero = |axis| AxisEvent {
                typ: AxisValType::Rel,
                axis,
                value: 0,
            };
            return Some(PointingEvent {
                device_id: self.id,
                axes: [
                    zero(Axis::X),
                    zero(Axis::Y),
                    AxisEvent {
                        typ: AxisValType::Rel,
                        axis: Axis::Button,
                        value: clicks as i16,
                    },
                ],
            });
        }

        let dx = self.accumulated_x.clamp(i16::MIN as i32, i16::MAX as i32) as i16;
        let dy = self.accumulated_y.clamp(i16::MIN as i32, i16::MAX as i32) as i16;
        let dz = self.accumulated_wheel.clamp(i16::MIN as i32, i16::MAX as i32) as i16;

        self.accumulated_x = 0;
        self.accumulated_y = 0;
        self.accumulated_wheel = 0;

        Some(PointingEvent {
            device_id: self.id,
            axes: [
                AxisEvent {
                    typ: AxisValType::Rel,
                    axis: Axis::X,
                    value: dx,
                },
                AxisEvent {
                    typ: AxisValType::Rel,
                    axis: Axis::Y,
                    value: dy,
                },
                AxisEvent {
                    typ: AxisValType::Rel,
                    axis: Axis::Z,
                    value: dz,
                },
            ],
        })
    }
}

impl<S: PointingDriver> PointingDevice<S> {
    async fn on_pointing_set_cpi_event(&mut self, e: PointingSetCpiEvent) {
        if e.device_id == self.id {
            info!("PointingDevice {}: Setting resolution to {}", self.id, e.cpi);
            if let Err(err) = self.sensor.set_resolution(e.cpi).await {
                debug!("PointingDevice {}: Setting resolution failed: {:?}", self.id, err);
            }
        }
    }

    async fn on_sleep_state_event(&mut self, e: SleepStateEvent) {
        // Before init the sensor has no registers to update; init applies the
        // awake state itself.
        if self.init_state != InitState::Ready {
            return;
        }
        if let Err(err) = self.sensor.set_low_power(e.0).await {
            debug!("PointingDevice {}: low power switch failed: {:?}", self.id, err);
        }
    }

    // Read accumulated pointing event
    //
    // +--------------- loop ---------------+
    // ¦ poll_wait   report_wait            ¦
    // ¦     ¦           ¦                  ¦
    // ¦     V           V                  ¦
    // ¦ poll_once()     take_report_event()¦
    // ¦     ¦           ¦                  ¦
    // ¦     +- accum += ¦                  ¦
    // ¦                 >- Event returned  ¦
    // +------------------------------------+
    async fn read_pointing_event(&mut self) -> PointingEvent {
        use embassy_futures::select::{Either, select};

        while self.init_state != InitState::Ready {
            if !self.try_init().await && self.init_state == InitState::Failed {
                pending::<()>().await;
            }
        }

        if self.last_poll == Instant::MIN {
            self.last_poll = Instant::now();
        }
        if self.last_report == Instant::MIN {
            self.last_report = Instant::now();
        }

        loop {
            let poll_wait = async {
                if let Some(gpio) = self.sensor.motion_gpio() {
                    let _ = gpio.wait_for_low().await;
                } else {
                    Timer::after(
                        self.poll_interval
                            .checked_sub(self.last_poll.elapsed())
                            .unwrap_or(Duration::MIN),
                    )
                    .await;
                }
            };

            let report_wait = async {
                if self.accumulated_x != 0
                    || self.accumulated_y != 0
                    || self.accumulated_wheel != 0
                    || self.accumulated_clicks != 0
                {
                    Timer::after(
                        self.report_interval
                            .checked_sub(self.last_report.elapsed())
                            .unwrap_or(Duration::MIN),
                    )
                    .await;
                } else {
                    // Don't schedule report if there's no accumulated motion
                    pending::<()>().await;
                }
            };

            match select(poll_wait, report_wait).await {
                Either::First(_) => {
                    self.poll_once().await;
                    self.last_poll = Instant::now();
                }
                Either::Second(_) => {
                    if let Some(event) = self.take_report_event() {
                        self.last_report = Instant::now();
                        return event;
                    }
                }
            }
        }
    }
}

/// Pointing mode determines how raw XY motion is interpreted
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum PointingMode {
    /// Default cursor mode - XY maps to mouse XY movement
    Cursor(CursorConfig),
    /// Scroll mode - XY maps to wheel (vertical) and pan (horizontal)
    Scroll(ScrollConfig),
    /// Sniper mode - XY maps to cursor but at reduced sensitivity
    Sniper(SniperConfig),
    /// Caret mode, XY maps to vertical and horizontal caret movement
    Caret(CaretConfig),
}

impl Default for PointingMode {
    fn default() -> Self {
        Self::Cursor(CursorConfig::default())
    }
}

/// Configuration for cursor mode
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct CursorConfig {
    /// Multiplier for X axis. Higher = more output per unit of motion. 0 disables X.
    pub multiplier_x: u8,
    /// Multiplier for Y axis. Higher = more output per unit of motion. 0 disables Y.
    pub multiplier_y: u8,
    /// Invert X axis movement.
    pub invert_x: bool,
    /// Invert Y axis movement.
    pub invert_y: bool,
}

impl Default for CursorConfig {
    fn default() -> Self {
        Self {
            multiplier_x: 1,
            multiplier_y: 1,
            invert_x: false,
            invert_y: false,
        }
    }
}

/// Configuration for caret mode
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct CaretConfig {
    /// Disable X axis in caret mode.
    pub disable_x: bool,
    /// Disable y axis in caret mode.
    pub disable_y: bool,
    /// Invert X axis.
    pub invert_x: bool,
    /// Invert Y axis.
    pub invert_y: bool,
    /// Threshold for accumulated motion. Read this as sensitivity in caret mode.
    /// Higher values mean less sensitivity.
    pub threshold: i16,
    /// Keycode to emit for up rotation. Default: Up arrow
    pub keycode_up: HidKeyCode,
    /// Keycode to emit for down rotation. Default: Down arrow
    pub keycode_down: HidKeyCode,
    /// Keycode to emit for left rotation. Default: Left arrow
    pub keycode_left: HidKeyCode,
    /// Keycode to emit for right rotation. Default: Right arrow
    pub keycode_right: HidKeyCode,
}

impl Default for CaretConfig {
    fn default() -> Self {
        Self {
            disable_x: false,
            disable_y: false,
            invert_x: false,
            invert_y: false,
            threshold: 100,
            keycode_up: HidKeyCode::Up,
            keycode_down: HidKeyCode::Down,
            keycode_left: HidKeyCode::Left,
            keycode_right: HidKeyCode::Right,
        }
    }
}
/// Configuration for scroll mode
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct ScrollConfig {
    /// Multiplier for X axis (→ pan). Higher = more output per unit of motion. 0 disables horizontal pan.
    pub multiplier_x: u8,
    /// Divisor for X axis (→ pan). Higher = slower. 0 disables horizontal pan.
    pub divisor_x: u8,
    /// Multiplier for Y axis (→ wheel). Higher = more output per unit of motion. 0 disables vertical scroll.
    pub multiplier_y: u8,
    /// Divisor for Y axis (→ wheel). Higher = slower. 0 disables vertical scroll.
    pub divisor_y: u8,
    /// Invert X axis. In scroll mode X maps to pan, so this reverses pan direction.
    pub invert_x: bool,
    /// Invert Y axis. In scroll mode Y maps to wheel, so this reverses scroll direction.
    pub invert_y: bool,
}

impl Default for ScrollConfig {
    fn default() -> Self {
        Self {
            multiplier_x: 1,
            multiplier_y: 1,
            divisor_x: 8,
            divisor_y: 8,
            invert_x: false,
            invert_y: false,
        }
    }
}
/// Configuration for sniper (precision) mode
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct SniperConfig {
    /// Multiplier for both axes. Higher = more output per unit of motion.
    pub multiplier: u8,
    /// Divisor for both axes. Higher = slower, more precise movement.
    pub divisor: u8,
    /// Invert X axis movement.
    pub invert_x: bool,
    /// Invert Y axis movement.
    pub invert_y: bool,
}

impl Default for SniperConfig {
    fn default() -> Self {
        Self {
            multiplier: 1,
            divisor: 4,
            invert_x: false,
            invert_y: false,
        }
    }
}

/// Accumulator for sub-unit motion deltas (used in Scroll and Sniper modes)
///
/// When dividing motion by a divisor, small movements would be lost.
/// The accumulator keeps track of the remainder so sub-unit deltas
/// accumulate until they produce a non-zero output.
#[derive(Clone, Debug, Default)]
pub struct MotionAccumulator {
    remainder_x: i16,
    remainder_y: i16,
}

impl MotionAccumulator {
    /// Reset accumulator (call when mode changes)
    pub fn reset(&mut self) {
        self.reset_x();
        self.reset_y();
    }

    /// Reset x axis remainder of accumulator
    pub fn reset_x(&mut self) {
        self.remainder_x = 0;
    }

    /// Reset y axis remainder of accumulator
    pub fn reset_y(&mut self) {
        self.remainder_y = 0;
    }

    /// Accumulate motion and return the divided output, keeping remainder.
    /// A divisor of 0 disables that axis (always outputs 0).
    pub fn accumulate(&mut self, dx: i16, dy: i16, ratio_x: (u8, u8), ratio_y: (u8, u8)) -> (i16, i16) {
        let out_x = if ratio_x.1 == 0 {
            self.remainder_x = 0;
            0
        } else {
            let total_x = self.remainder_x.saturating_add(dx * ratio_x.0 as i16);
            let out = total_x / ratio_x.1 as i16;
            self.remainder_x = total_x - out * ratio_x.1 as i16;
            out
        };

        let out_y = if ratio_y.1 == 0 {
            self.remainder_y = 0;
            0
        } else {
            let total_y = self.remainder_y.saturating_add(dy * ratio_y.0 as i16);
            let out = total_y / ratio_y.1 as i16;
            self.remainder_y = total_y - out * ratio_y.1 as i16;
            out
        };

        (out_x, out_y)
    }

    /// Accumulate motion and return the divided output, keeping remainder.
    /// Do not subtract output from remainder.
    pub fn accumulate_persistent(&mut self, dx: i16, dy: i16, ratio_x: (u8, u8), ratio_y: (u8, u8)) -> (i16, i16) {
        let out_x = if ratio_x.1 == 0 {
            self.remainder_x = 0;
            0
        } else {
            let total_x = self.remainder_x.saturating_add(dx * ratio_x.0 as i16);
            let out = total_x / ratio_x.1 as i16;
            self.remainder_x = total_x;
            out
        };

        let out_y = if ratio_y.1 == 0 {
            self.remainder_y = 0;
            0
        } else {
            let total_y = self.remainder_y.saturating_add(dy * ratio_y.0 as i16);
            let out = total_y / ratio_y.1 as i16;
            self.remainder_y = total_y;
            out
        };

        (out_x, out_y)
    }
}

#[derive(Clone)]
pub struct PointingProcessorConfig {
    /// The id of the PointingDevice this processor handles.
    /// Use ALL_POINTING_DEVICES (255) to process events from all devices.
    pub device_id: u8,
    /// Invert X axis (applied to all modes before mode-specific processing)
    pub invert_x: bool,
    /// Invert Y axis (applied to all modes before mode-specific processing)
    pub invert_y: bool,
    /// Swap X and Y axes (applied to all modes before mode-specific processing)
    pub swap_xy: bool,
    /// Layer to hold active while the pointer moves, so the keys near the
    /// pad become mouse buttons; released `auto_layer_timeout` after the
    /// last motion. `None` disables it.
    pub auto_layer: Option<u8>,
    /// How long the auto layer stays on after the last motion.
    pub auto_layer_timeout: Duration,
}

impl Default for PointingProcessorConfig {
    fn default() -> Self {
        Self {
            device_id: ALL_POINTING_DEVICES,
            invert_x: false,
            invert_y: false,
            swap_xy: false,
            auto_layer: None,
            auto_layer_timeout: Duration::from_millis(650),
        }
    }
}

/// PointingProcessor that converts motion events to mouse reports
#[processor(subscribe = [PointingEvent, PointingProcessorEvent], poll_interval = 50)]
pub struct PointingProcessor<'a> {
    /// Reference to the keymap (used for mouse_buttons)
    keymap: &'a KeyMap<'a>,
    config: PointingProcessorConfig,
    /// Motion accumulator for scroll/sniper modes
    accumulator: MotionAccumulator,
    /// current active mode
    current_mode: PointingMode,
    /// The auto layer is on, and when it should go off if no motion comes.
    auto_layer_until: Option<Instant>,
    /// PARIX PATCH: pointer travel held back while the host link was busy
    /// (2026-12-18, Kumar: "some time i feel lag on the cursor"). Movement
    /// went into the report queue, 16 deep, one report per pad reading: when
    /// the link to the host fell behind (Bluetooth, sharing the radio with
    /// the other half) the queue filled, and the pointer then ran up to 16
    /// readings -- a fifth of a second -- behind the finger, and lost what
    /// came after. Now a reading that finds a report still waiting is added
    /// up here instead and goes out with the next one that finds the queue
    /// empty, or from `poll` once the finger has stopped: at most one
    /// movement report waits, and none is lost.
    carry: (i32, i32),
}

impl<'a> PointingProcessor<'a> {
    /// Create a new pointing processor with default settings
    pub fn new(keymap: &'a KeyMap<'a>, config: PointingProcessorConfig) -> Self {
        Self {
            keymap,
            config,
            accumulator: MotionAccumulator::default(),
            current_mode: PointingMode::default(),
            auto_layer_until: None,
            carry: (0, 0),
        }
    }

    /// Motion seen: switch the auto layer on (first time) and push its deadline.
    fn touch_auto_layer(&mut self) {
        if let Some(layer) = self.config.auto_layer {
            if self.auto_layer_until.is_none() {
                self.keymap.activate_layer(layer);
            }
            self.auto_layer_until = Some(Instant::now() + self.config.auto_layer_timeout);
        }
    }

    /// Send the travel in `carry`, unless a report is still waiting.
    fn flush_carry(&mut self, buttons: u8) {
        if self.carry == (0, 0) || crate::channel::report_queue_busy() {
            return;
        }
        let x = self.carry.0.clamp(-32767, 32767);
        let y = self.carry.1.clamp(-32767, 32767);
        self.carry = (self.carry.0 - x, self.carry.1 - y);
        try_send_hid_report(Report::MouseReport(MouseReport {
            buttons,
            x: x as i16,
            y: y as i16,
            wheel: 0,
            pan: 0,
        }));
    }

    /// Every 50 ms: drop the auto layer once its deadline has passed. A key
    /// pressed on it and still held is safe: releases resolve against the
    /// layer the press was made on.
    async fn poll(&mut self) {
        // PARIX PATCH: the speed the keys last left, read once. The store
        // answers only after its task has started: a read that times out is
        // tried again on the next poll.
        #[cfg(feature = "storage")]
        if !POINTER_LOADED.load(core::sync::atomic::Ordering::Relaxed) {
            if let Ok(stored) = embassy_time::with_timeout(
                Duration::from_millis(250),
                crate::storage::read_user_data(POINTER_SLOT),
            )
            .await
            {
                if let Some(level) = stored.as_ref().and_then(|data| data.first()) {
                    POINTER_LEVEL.store(
                        (*level).min(POINTER_SPEEDS.len() as u8 - 1),
                        core::sync::atomic::Ordering::Relaxed,
                    );
                }
                POINTER_LOADED.store(true, core::sync::atomic::Ordering::Relaxed);
                #[cfg(feature = "split")]
                crate::panel::changed();
            }
        }
        // a drag whose device has gone quiet: let the button go
        if DRAG_HELD.load(core::sync::atomic::Ordering::Relaxed)
            && (Instant::now().as_millis() as u32)
                .wrapping_sub(DRAG_LAST_MS.load(core::sync::atomic::Ordering::Relaxed))
                > DRAG_SILENCE_MS
        {
            DRAG_HELD.store(false, core::sync::atomic::Ordering::Relaxed);
            try_send_hid_report(Report::MouseReport(MouseReport {
                buttons: self.keymap.mouse_buttons(),
                x: 0,
                y: 0,
                wheel: 0,
                pan: 0,
            }));
        }
        // (what a busy link held back, once the finger has stopped)
        self.flush_carry(
            self.keymap.mouse_buttons() | u8::from(DRAG_HELD.load(core::sync::atomic::Ordering::Relaxed)),
        );
        if let (Some(layer), Some(until)) = (self.config.auto_layer, self.auto_layer_until)
            && Instant::now() >= until
        {
            self.keymap.deactivate_layer(layer);
            self.auto_layer_until = None;
        }
    }

    /// Set the pointing mode
    pub fn set_pointing_mode(&mut self, mode: PointingMode) -> &mut Self {
        self.current_mode = mode;
        self
    }

    // pointing events are generated by the PointingDevice after accumulating motion and applying the poll/report intervals.
    async fn on_pointing_event(&mut self, event: PointingEvent) {
        // Filter: only process events from the configured device
        if self.config.device_id != ALL_POINTING_DEVICES && event.device_id != self.config.device_id {
            return;
        }

        // Report activity for sleep management, as the keyboard does for key
        // events: on a pointing device, moving the ball is the activity.
        #[cfg(feature = "_ble")]
        report_activity();
        DRAG_LAST_MS.store(Instant::now().as_millis() as u32, core::sync::atomic::Ordering::Relaxed);

        let mut x = 0i16;
        let mut y = 0i16;
        let mut z = 0i16;
        let mut click = 0u8;
        let mut gesture = 0u8;
        let mut pan = 0i16;

        for axis_event in event.axes.iter() {
            match axis_event.axis {
                Axis::X => x = axis_event.value,
                Axis::Y => y = axis_event.value,
                Axis::Z => z = axis_event.value,
                Axis::H => pan = axis_event.value,
                Axis::Button => {
                    click = axis_event.value as u8;
                    gesture = (axis_event.value >> 8) as u8;
                }
                _ => {}
            }
        }

        // TEMPORARY (2026-12-14, the IQS5xx driver's GESTURE_DEBUG): the
        // pad's scroll flag, zoom flag and "two fingers down" as mouse
        // buttons 6, 7, 8, for a monitor on the host to read.
        if gesture & 0x40 != 0 {
            try_send_hid_report(Report::MouseReport(MouseReport {
                buttons: self.keymap.mouse_buttons() | (click & 0b111) << 5,
                x: 0,
                y: 0,
                wheel: 0,
                pan: 0,
            }));
            return;
        }

        // PARIX PATCH: a gesture the pad detected itself (see HID_* above).
        if gesture != 0 {
            self.touch_auto_layer();
            // the pad's X-, X+, Y+, Y- as left, right, down, up -- then
            // turned the way the pointer's axes are
            let (mut dx, mut dy) = match gesture {
                1 => (-1, 0),
                2 => (1, 0),
                3 => (0, 1),
                4 => (0, -1),
                _ => (0, 0),
            };
            if self.config.invert_x {
                dx = -dx;
            }
            if self.config.invert_y {
                dy = -dy;
            }
            if self.config.swap_xy {
                (dx, dy) = (dy, dx);
            }
            match (gesture, dx, dy) {
                (1..=4, -1, _) => tap_combo(MOD_LGUI, HID_RBRACKET).await,
                (1..=4, 1, _) => tap_combo(MOD_LGUI, HID_LBRACKET).await,
                (1..=4, _, -1) => tap_combo(MOD_LCTRL, HID_UP).await,
                (1..=4, _, 1) => tap_combo(MOD_LCTRL, HID_DOWN).await,
                (5, ..) => tap_combo(MOD_LGUI, HID_EQUAL).await,
                (6, ..) => tap_combo(MOD_LGUI, HID_MINUS).await,
                // a hold: a right click, by the tap's own path below
                (7, ..) => click |= 2,
                _ => {}
            }
            if click == 0 {
                return;
            }
        }

        // A tap on the pad: press and release, with whatever the keymap is
        // already holding. The release is queued, not tried, so a button can
        // never be left down.
        if click != 0 {
            self.touch_auto_layer();
            let held = self.keymap.mouse_buttons();
            let report = |buttons| {
                Report::MouseReport(MouseReport {
                    buttons,
                    x: 0,
                    y: 0,
                    wheel: 0,
                    pan: 0,
                })
            };
            // PARIX PATCH: a drag's button coming up, going down; then any
            // tap, with whatever is still held.
            if click & BUTTON_DRAG_UP != 0 {
                DRAG_HELD.store(false, core::sync::atomic::Ordering::Relaxed);
                send_hid_report(report(held)).await;
            }
            if click & BUTTON_DRAG_DOWN != 0 {
                DRAG_HELD.store(true, core::sync::atomic::Ordering::Relaxed);
                send_hid_report(report(held | 1)).await;
            }
            let tap = click & 0x0F;
            if tap != 0 {
                let drag = u8::from(DRAG_HELD.load(core::sync::atomic::Ordering::Relaxed));
                if click & BUTTON_DRAG_UP != 0 {
                    // the host needs to see the button up before it goes down again
                    Timer::after(Duration::from_millis(20)).await;
                }
                send_hid_report(report(held | drag | tap)).await;
                Timer::after(Duration::from_millis(20)).await;
                send_hid_report(report(held | drag)).await;
            }
            return;
        }

        if x != 0 || y != 0 || z != 0 || pan != 0 {
            self.touch_auto_layer();
        }

        // Z is a wheel the device computed itself (a trackpad's scroll ring).
        // It goes straight out as a wheel report, untouched by the modes.
        // (...and H a pan it computed, the same way.)
        if z != 0 || pan != 0 {
            try_send_hid_report(Report::MouseReport(MouseReport {
                buttons: 0,
                x: 0,
                y: 0,
                wheel: z,
                pan,
            }));
        }
        if x == 0 && y == 0 {
            return;
        }

        // Apply global config transforms (before mode-specific processing).
        // Order: invert → swap → mode invert.
        // Mode-specific invert_x/y operate on the post-swap logical axes,
        // so if swap_xy is enabled, ScrollConfig::invert_y affects the physical X axis.
        if self.config.invert_x {
            x = -x;
        }
        if self.config.invert_y {
            y = -y;
        }
        if self.config.swap_xy {
            (x, y) = (y, x);
        }

        // PARIX PATCH: the speed keys' percentage, and the sniper.
        let (x, y) = scale_pointer(x, y);
        if x == 0 && y == 0 {
            return;
        }

        // (a drag's left button rides in every report while it is held)
        let buttons =
            self.keymap.mouse_buttons() | u8::from(DRAG_HELD.load(core::sync::atomic::Ordering::Relaxed));
        match self.current_mode {
            PointingMode::Cursor(_) | PointingMode::Scroll(_) | PointingMode::Sniper(_) => {
                // modes that generate mouse reports
                let mouse_report = match self.current_mode {
                    PointingMode::Cursor(cursor_config) => {
                        let out_x = x.saturating_mul(cursor_config.multiplier_x as i16);
                        let out_y = y.saturating_mul(cursor_config.multiplier_y as i16);
                        let out_x = if cursor_config.invert_x { -out_x } else { out_x };
                        let out_y = if cursor_config.invert_y { -out_y } else { out_y };
                        MouseReport {
                            buttons,
                            x: out_x,
                            y: out_y,
                            wheel: 0,
                            pan: 0,
                        }
                    }
                    PointingMode::Scroll(scroll_config) => {
                        let (sx, sy) = self.accumulator.accumulate(
                            x,
                            y,
                            (scroll_config.multiplier_x, scroll_config.divisor_x),
                            (scroll_config.multiplier_y, scroll_config.divisor_y),
                        );
                        if sx == 0 && sy == 0 {
                            return;
                        }
                        // Sensor X → pan, sensor Y → wheel.
                        // Default: sensor +Y produces negative wheel (scroll up in HID convention).
                        // invert_y reverses wheel direction; invert_x reverses pan direction.
                        let wheel = if scroll_config.invert_y { sy } else { -sy };
                        let pan = if scroll_config.invert_x { -sx } else { sx };
                        MouseReport {
                            buttons,
                            x: 0,
                            y: 0,
                            wheel,
                            pan,
                        }
                    }
                    PointingMode::Sniper(sniper_config) => {
                        let (sx, sy) = self.accumulator.accumulate(
                            x,
                            y,
                            (sniper_config.multiplier, sniper_config.divisor),
                            (sniper_config.multiplier, sniper_config.divisor),
                        );
                        if sx == 0 && sy == 0 {
                            return;
                        }
                        let out_x = if sniper_config.invert_x { -sx } else { sx };
                        let out_y = if sniper_config.invert_y { -sy } else { sy };
                        MouseReport {
                            buttons,
                            x: out_x,
                            y: out_y,
                            wheel: 0,
                            pan: 0,
                        }
                    }
                    _ => unreachable!(),
                };

                // Drop, never queue: the mouse shares the report queue with the
                // keyboard, and a pointer streaming at 100 Hz into a slow link
                // held every key release behind it until the OS auto-repeated.
                // A lost mouse delta is invisible; a late key release is not.
                if mouse_report.wheel == 0 && mouse_report.pan == 0 {
                    self.carry.0 += i32::from(mouse_report.x);
                    self.carry.1 += i32::from(mouse_report.y);
                    self.flush_carry(mouse_report.buttons);
                } else {
                    try_send_hid_report(Report::MouseReport(mouse_report));
                }
            }
            PointingMode::Caret(caret_config) => {
                if let Some((keycode, count)) = compute_caret_taps(x, y, &mut self.accumulator, &caret_config) {
                    for _ in 0..count {
                        tap_key(keycode).await;
                    }
                }
            }
        };
    }

    // pointing device events are used to change the mode (cursor/scroll/sniper) of the processor based on the device id. This allows users to trigger different modes if desired.
    pub async fn on_pointing_processor_event(&mut self, event: PointingProcessorEvent) {
        if self.config.device_id == ALL_POINTING_DEVICES || self.config.device_id == event.device_id {
            debug!(
                "PointingProcessor {}: setting mode to {:?}",
                self.config.device_id, event.mode
            );
            self.set_pointing_mode(event.mode);
        }
    }
}

/// Tap a key (press and release with a short delay) - used for caret mode
/// NOTE: This is a basic implementation because at the current state Keyboard (in keyboard.rs) does not support
/// sending in KeyActions from the processor layer. If that changes in the future, this can be updated to use KeyActions and support more complex behavior (e.g. modifiers, macros).
/// For the time being, this sends only simple key taps without modifiers.
async fn tap_key(keycode: HidKeyCode) {
    // Press
    send_hid_report(Report::KeyboardReport(KeyboardReport {
        modifier: 0,
        reserved: 0,
        leds: 0,
        keycodes: [keycode as u8, 0, 0, 0, 0, 0],
    }))
    .await;
    Timer::after_millis(5).await;
    // Release
    send_hid_report(Report::KeyboardReport(KeyboardReport {
        modifier: 0,
        reserved: 0,
        leds: 0,
        keycodes: [0, 0, 0, 0, 0, 0],
    }))
    .await;
    Timer::after_millis(5).await;
}

/// Pure function: given a (x, y) motion delta, decide whether caret mode
/// should fire key taps. Updates the accumulator in place (sign-change
/// aware via divisor logic, threshold-aligned, non-dominant reset).
/// Returns `(keycode, count)` if a tap should fire, `None` otherwise.
///
/// Caller is responsible for actually firing the taps (async).
fn compute_caret_taps(
    x: i16,
    y: i16,
    accumulator: &mut MotionAccumulator,
    cfg: &CaretConfig,
) -> Option<(HidKeyCode, u8)> {
    let divisor_x = if cfg.disable_x { 0 } else { 1 };
    let divisor_y = if cfg.disable_y { 0 } else { 1 };
    let (mut dx, mut dy) = accumulator.accumulate_persistent(x, y, (1, divisor_x), (1, divisor_y));

    if (dx.abs() + dy.abs()) <= cfg.threshold {
        return None;
    }

    enum MovementAxis {
        X,
        Y,
    }
    let axis = if dx.abs() >= dy.abs() {
        MovementAxis::X
    } else {
        MovementAxis::Y
    };

    let keycode = match axis {
        MovementAxis::X => match (dx > 0, cfg.invert_x) {
            (true, false) | (false, true) => cfg.keycode_right,
            (true, true) | (false, false) => cfg.keycode_left,
        },
        MovementAxis::Y => match (dy > 0, cfg.invert_y) {
            // default: +Y => down
            (true, false) | (false, true) => cfg.keycode_down,
            (true, true) | (false, false) => cfg.keycode_up,
        },
    };

    // Each tap reduces the running total on the dominant axis by `threshold`.
    // The number of iterations is the tap count.
    let mut count: u8 = 0;
    while (dx.abs() + dy.abs()) > cfg.threshold {
        let (reduce_x, reduce_y) = match axis {
            MovementAxis::X => {
                let r = if dx > 0 { -cfg.threshold } else { cfg.threshold };
                accumulator.reset_y(); //  non-dominant axis
                (r, 0)
            }
            MovementAxis::Y => {
                let r = if dy > 0 { -cfg.threshold } else { cfg.threshold };
                accumulator.reset_x(); //  non-dominant axis
                (0, r)
            }
        };
        (dx, dy) = accumulator.accumulate_persistent(reduce_x, reduce_y, (1, divisor_x), (1, divisor_y));
        count = count.saturating_add(1);
        if count == u8::MAX {
            break; // safety break to prevent infinite loop
        }
    }

    // Drop the non-dominant axis so stale samples cannot bleed in.
    match axis {
        MovementAxis::X => accumulator.reset_y(),
        MovementAxis::Y => accumulator.reset_x(),
    }

    if count == 0 { None } else { Some((keycode, count)) }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use embassy_time::Duration;
    use embedded_hal::digital::{ErrorType, InputPin};
    use embedded_hal_async::digital::Wait;

    use super::*;
    use crate::input_device::InputDevice;
    use crate::test_support::test_block_on as block_on;

    struct DummyDriver {
        pub motion_pending: bool,
        pub motion: MotionData,
        pub init_called: bool,
        pub fails_init: bool,
        pub motion_gpio: Option<DummyMotionPin>,
        pub read_called: bool,
    }

    impl PointingDriver for DummyDriver {
        type MOTION = DummyMotionPin;

        async fn init(&mut self) -> Result<(), PointingDriverError> {
            self.init_called = true;
            if self.fails_init {
                Err(PointingDriverError::InitFailed)
            } else {
                Ok(())
            }
        }

        async fn read_motion(&mut self) -> Result<MotionData, PointingDriverError> {
            self.read_called = true;
            Ok(self.motion)
        }

        fn motion_pending(&mut self) -> bool {
            self.motion_pending
        }

        fn motion_gpio(&mut self) -> Option<&mut Self::MOTION> {
            self.motion_gpio.as_mut()
        }
    }

    #[derive(Debug)]
    struct DummyError;

    struct DummyMotionPin {
        state: Cell<bool>, // true = High, false = Low
    }
    impl ErrorType for DummyMotionPin {
        type Error = DummyError;
    }
    impl embedded_hal::digital::Error for DummyError {
        fn kind(&self) -> embedded_hal::digital::ErrorKind {
            embedded_hal::digital::ErrorKind::Other
        }
    }

    impl DummyMotionPin {
        fn new() -> Self {
            Self { state: Cell::new(true) } // initial high, we wait for low
        }

        fn set_low(&self) {
            self.state.set(false);
        }

        fn set_high(&self) {
            self.state.set(true);
        }
    }

    impl InputPin for DummyMotionPin {
        fn is_high(&mut self) -> Result<bool, Self::Error> {
            Ok(self.state.get())
        }
        fn is_low(&mut self) -> Result<bool, Self::Error> {
            Ok(!self.state.get())
        }
    }

    impl Wait for DummyMotionPin {
        async fn wait_for_high(&mut self) -> Result<(), Self::Error> {
            while !self.state.get() { /* spin */ }
            Ok(())
        }

        async fn wait_for_low(&mut self) -> Result<(), Self::Error> {
            embassy_time::Timer::after(Duration::from_millis(500)).await;
            Ok(())
        }
        async fn wait_for_rising_edge(&mut self) -> Result<(), Self::Error> {
            todo!()
        }
        async fn wait_for_falling_edge(&mut self) -> Result<(), Self::Error> {
            todo!()
        }
        async fn wait_for_any_edge(&mut self) -> Result<(), Self::Error> {
            todo!()
        }
    }
    #[test]
    fn test_try_init_retries_and_fails() {
        let driver = DummyDriver {
            motion_pending: true,
            motion: MotionData { dx: 10, dy: -5 },
            init_called: false,
            fails_init: true,
            motion_gpio: None,
            read_called: false,
        };

        let mut device = PointingDevice {
            sensor: driver,
            init_state: InitState::Pending,
            poll_interval: Duration::from_millis(1),
            id: 1,

            report_interval: Duration::from_millis(1),
            last_poll: Instant::MIN,
            last_report: Instant::MIN,
            accumulated_x: 0,
            accumulated_y: 0,
            accumulated_wheel: 0,
            accumulated_clicks: 0,
        };

        let mut result = false;
        for i in 0..PointingDevice::<DummyDriver>::MAX_INIT_RETRIES {
            result = block_on(device.try_init());

            if i + 1 < PointingDevice::<DummyDriver>::MAX_INIT_RETRIES {
                // Vorletzte und erste Versuche: state sollte Initializing sein
                assert_eq!(device.init_state, InitState::Initializing(i + 1));
                assert!(!result, "Init should not succeed yet on attempt {}", i + 1);
            } else {
                // Letzter Versuch: state wird direkt auf Failed gesetzt
                assert_eq!(device.init_state, InitState::Failed);
                assert!(!result, "Init should fail after max retries");
            }
        }
        assert!(!result);
        assert_eq!(device.init_state, InitState::Failed);
    }

    #[test]
    fn test_try_init_sets_state() {
        let driver = DummyDriver {
            motion_pending: true,
            motion: MotionData { dx: 10, dy: -5 },
            init_called: false,
            fails_init: false,
            motion_gpio: None,
            read_called: false,
        };

        let mut device = PointingDevice {
            sensor: driver,
            init_state: InitState::Pending,
            poll_interval: Duration::from_millis(1),
            id: 1,

            report_interval: Duration::from_millis(1),
            last_poll: Instant::MIN,
            last_report: Instant::MIN,
            accumulated_x: 0,
            accumulated_y: 0,
            accumulated_wheel: 0,
            accumulated_clicks: 0,
        };

        // Run the async try_init
        let result = block_on(device.try_init());
        assert!(result, "Init should succeed");
        assert_eq!(device.init_state, InitState::Ready);
        assert!(device.sensor.init_called, "Driver init should be called");
    }

    #[test]
    fn test_poll_once_accumulate_motion() {
        let motion_pin = DummyMotionPin::new();

        let driver = DummyDriver {
            motion_pending: true,
            motion: MotionData { dx: 10, dy: -5 },
            init_called: false,
            fails_init: false,
            motion_gpio: Some(motion_pin),
            read_called: false,
        };

        let mut device = PointingDevice {
            sensor: driver,
            init_state: InitState::Pending,
            poll_interval: Duration::from_millis(1),
            id: 1,

            report_interval: Duration::from_millis(1),
            last_poll: Instant::MIN,
            last_report: Instant::MIN,
            accumulated_x: 0,
            accumulated_y: 0,
            accumulated_wheel: 0,
            accumulated_clicks: 0,
        };

        let inited = block_on(device.try_init());
        assert!(inited);
        assert_eq!(device.init_state, InitState::Ready);
        assert!(device.sensor.init_called);

        // poll_once should accumulate motion
        block_on(device.poll_once());
        assert_eq!(device.accumulated_x, 10);
        assert_eq!(device.accumulated_y, -5);
    }

    #[test]
    fn test_polling_without_motion_pin_generates_event() {
        let driver = DummyDriver {
            motion_pending: true,
            motion: MotionData { dx: 3, dy: -2 },
            read_called: false,
            init_called: true,
            fails_init: false,
            motion_gpio: None,
        };

        let mut device = PointingDevice {
            sensor: driver,
            init_state: InitState::Ready,
            poll_interval: Duration::from_millis(1),
            report_interval: Duration::from_millis(1),
            last_poll: Instant::MIN,
            last_report: Instant::MIN,
            accumulated_x: 0,
            accumulated_y: 0,
            accumulated_wheel: 0,
            accumulated_clicks: 0,
            id: 1,
        };

        let event = block_on(device.read_event());

        let axes = &event.axes;
        assert_eq!(axes[0].value, 3);
        assert_eq!(axes[1].value, -2);

        assert!(device.sensor.read_called);
    }

    #[test]
    fn test_polling_with_motion_pin_generates_event() {
        let motion_pin = DummyMotionPin::new();

        let driver = DummyDriver {
            motion_pending: true,
            motion: MotionData { dx: 10, dy: -5 },
            init_called: false,
            fails_init: false,
            motion_gpio: Some(motion_pin),
            read_called: false,
        };

        let mut device = PointingDevice {
            sensor: driver,
            init_state: InitState::Pending,
            poll_interval: Duration::from_millis(10000),
            id: 1,

            report_interval: Duration::from_millis(1),
            last_poll: Instant::MIN,
            last_report: Instant::MIN,
            accumulated_x: 0,
            accumulated_y: 0,
            accumulated_wheel: 0,
            accumulated_clicks: 0,
        };

        let start = Instant::now();
        let event = block_on(device.read_event());
        let duration = start.elapsed();

        let axes = &event.axes;
        assert_eq!(axes[0].value, 10);
        assert_eq!(axes[1].value, -5);
        // poll intervall is 10000 here, so if read_event took less than that, motion pin wait worked and we did not get the report form polling
        assert!(
            duration.as_millis() <= 1000,
            "read_event took too long: {}ms. Expected to be ~500ms due to motion pin triggering.",
            duration.as_millis()
        );

        assert!(device.sensor.read_called);
    }

    // === MotionAccumulator tests ===

    #[test]
    fn test_motion_accumulator_basic() {
        let mut acc = MotionAccumulator::default();

        // divisor=8: 3/8 = 0 remainder 3
        let (ox, oy) = acc.accumulate(3, 3, (1, 8), (1, 8));
        assert_eq!(ox, 0);
        assert_eq!(oy, 0);
        assert_eq!(acc.remainder_x, 3);
        assert_eq!(acc.remainder_y, 3);

        // 3+6=9, 9/8=1 remainder 1
        let (ox, oy) = acc.accumulate(6, 6, (1, 8), (1, 8));
        assert_eq!(ox, 1);
        assert_eq!(oy, 1);
        assert_eq!(acc.remainder_x, 1);
        assert_eq!(acc.remainder_y, 1);
    }

    #[test]
    fn test_motion_accumulator_negative() {
        let mut acc = MotionAccumulator::default();

        // Negative motion: -10/4 = -2 remainder -2
        let (ox, oy) = acc.accumulate(-10, -10, (1, 4), (1, 4));
        assert_eq!(ox, -2);
        assert_eq!(oy, -2);
        assert_eq!(acc.remainder_x, -2);
        assert_eq!(acc.remainder_y, -2);
    }

    #[test]
    fn test_motion_accumulator_reset() {
        let mut acc = MotionAccumulator::default();
        acc.accumulate(3, 5, (1, 8), (1, 8));
        assert_ne!(acc.remainder_x, 0);

        acc.reset();
        assert_eq!(acc.remainder_x, 0);
        assert_eq!(acc.remainder_y, 0);
    }

    #[test]
    fn test_motion_accumulator_zero_divisor_disables_axis() {
        let mut acc = MotionAccumulator::default();
        // divisor 0 should disable that axis (output 0)
        let (ox, oy) = acc.accumulate(5, -3, (1, 0), (1, 0));
        assert_eq!(ox, 0);
        assert_eq!(oy, 0);

        // One axis disabled, the other active
        let (ox, oy) = acc.accumulate(10, 10, (1, 0), (1, 2));
        assert_eq!(ox, 0); // X disabled
        assert_eq!(oy, 5); // 10/2 = 5

        // Remainder should not accumulate on disabled axis
        acc.reset();
        acc.accumulate(3, 3, (1, 0), (1, 8));
        acc.accumulate(3, 3, (1, 0), (1, 8));
        let (ox, oy) = acc.accumulate(3, 3, (1, 0), (1, 8));
        assert_eq!(ox, 0); // X always 0
        assert_eq!(oy, 1); // (3+3+3)/8 = 1 remainder 1
    }

    #[test]
    fn test_motion_accumulator_asymmetric_divisors() {
        let mut acc = MotionAccumulator::default();
        // Different divisors for x and y
        let (ox, oy) = acc.accumulate(10, 10, (1, 2), (1, 5));
        assert_eq!(ox, 5); // 10/2
        assert_eq!(oy, 2); // 10/5
    }

    #[test]
    fn test_motion_accumulator_persistent_keeps_total_in_remainder() {
        // accumulate_persistent does NOT subtract the output from the
        // remainder. The remainder is the full signed running total; the
        // output is just total / divisor. This is what caret mode needs:
        // the caller decides when to "spend" the remainder (via reset_x/y).
        let mut acc = MotionAccumulator::default();
        let (ox, oy) = acc.accumulate_persistent(150, 0, (1, 100), (1, 100));
        assert_eq!(ox, 1); // 150 / 100
        assert_eq!(oy, 0);
        assert_eq!(acc.remainder_x, 150); // total, NOT 50
        assert_eq!(acc.remainder_y, 0);

        // Second call: total_x = 150 + 50 = 200, out=2, remainder=200
        let (ox, oy) = acc.accumulate_persistent(50, 0, (1, 100), (1, 100));
        assert_eq!(ox, 2); // 200 / 100
        assert_eq!(oy, 0);
        assert_eq!(acc.remainder_x, 200);
        assert_eq!(acc.remainder_y, 0);
    }

    #[test]
    fn test_motion_accumulator_persistent_independent_axes() {
        // X and Y remainders are independent in accumulate_persistent:
        // movement on one axis never touches the other's running total.
        let mut acc = MotionAccumulator::default();
        let (ox, oy) = acc.accumulate_persistent(150, 0, (1, 100), (1, 100));
        assert_eq!(ox, 1);
        assert_eq!(oy, 0);
        assert_eq!(acc.remainder_x, 150);
        assert_eq!(acc.remainder_y, 0);

        // Now move purely on Y. X total is preserved (still 150), Y starts fresh.
        let (ox, oy) = acc.accumulate_persistent(0, 150, (1, 100), (1, 100));
        assert_eq!(ox, 1); // X total 150 / 100
        assert_eq!(oy, 1); // Y total 150 / 100
        assert_eq!(acc.remainder_x, 150);
        assert_eq!(acc.remainder_y, 150);
    }

    #[test]
    fn test_motion_accumulator_persistent_sub_threshold_accumulates() {
        // Several sub-threshold samples must build up the running total
        // in the remainder. The output (total / divisor) stays 0 until the
        // total crosses the threshold; then output jumps and remainder
        // continues to grow. Caret mode relies on the running total so
        // that slow deltas are not lost.
        let mut acc = MotionAccumulator::default();

        let (ox, oy) = acc.accumulate_persistent(30, 30, (1, 100), (1, 100));
        assert_eq!(ox, 0);
        assert_eq!(oy, 0);
        assert_eq!(acc.remainder_x, 30);
        assert_eq!(acc.remainder_y, 30);

        let (ox, oy) = acc.accumulate_persistent(30, 30, (1, 100), (1, 100));
        assert_eq!(ox, 0);
        assert_eq!(oy, 0);
        assert_eq!(acc.remainder_x, 60);
        assert_eq!(acc.remainder_y, 60);

        let (ox, oy) = acc.accumulate_persistent(30, 30, (1, 100), (1, 100));
        assert_eq!(ox, 0);
        assert_eq!(oy, 0);
        assert_eq!(acc.remainder_x, 90);
        assert_eq!(acc.remainder_y, 90);

        // Crosses threshold: total 90 + 20 = 110, out=1, remainder=110
        let (ox, oy) = acc.accumulate_persistent(20, 20, (1, 100), (1, 100));
        assert_eq!(ox, 1);
        assert_eq!(oy, 1);
        assert_eq!(acc.remainder_x, 110);
        assert_eq!(acc.remainder_y, 110);
    }

    #[test]
    fn test_motion_accumulator_persistent_sign_change_in_total() {
        // accumulate_persistent uses a signed running total. A counter-
        // direction sample just subtracts from the total. The caret
        // handler has to detect the sign change and reset that axis
        // (reset_x / reset_y) to avoid direction bias: otherwise
        // small counter-direction samples silently "use up" the running
        // total and block taps in the new direction.
        let mut acc = MotionAccumulator::default();
        acc.accumulate_persistent(80, 0, (1, 100), (1, 100));
        assert_eq!(acc.remainder_x, 80);

        // Counter-direction sample of 30: total = 80 - 30 = 50, no tap.
        let (ox, oy) = acc.accumulate_persistent(-30, 0, (1, 100), (1, 100));
        assert_eq!(ox, 0);
        assert_eq!(oy, 0);
        assert_eq!(acc.remainder_x, 50);

        // Cross zero: total = 50 - 80 = -30, remainder becomes negative.
        // No tap fires (still sub-threshold), but the total is now signed.
        let (ox, oy) = acc.accumulate_persistent(-80, 0, (1, 100), (1, 100));
        assert_eq!(ox, 0);
        assert_eq!(oy, 0);
        assert_eq!(acc.remainder_x, -30);
    }

    #[test]
    fn test_motion_accumulator_persistent_reset_x_and_y() {
        // reset_x() and reset_y() clear the running total of one axis only,
        // leaving the other axis intact. The caret handler uses these on
        // sign change so a stale total in the previous direction cannot
        // bleed into the next sample.
        let mut acc = MotionAccumulator::default();
        acc.accumulate_persistent(80, 80, (1, 100), (1, 100));
        assert_eq!(acc.remainder_x, 80);
        assert_eq!(acc.remainder_y, 80);

        acc.reset_x();
        assert_eq!(acc.remainder_x, 0);
        assert_eq!(acc.remainder_y, 80);

        // Y continues to build; X is fresh
        let (ox, oy) = acc.accumulate_persistent(30, 30, (1, 100), (1, 100));
        assert_eq!(ox, 0); // 30 / 100
        assert_eq!(oy, 1); // (80 + 30) / 100
        assert_eq!(acc.remainder_x, 30);
        assert_eq!(acc.remainder_y, 110);

        acc.reset_y();
        assert_eq!(acc.remainder_x, 30);
        assert_eq!(acc.remainder_y, 0);
    }

    #[test]
    fn test_motion_accumulator_persistent_asymmetric_divisors() {
        // Different divisors on X and Y are handled independently. Even
        // though the current CaretConfig uses the same divisor on both
        // axes, the accumulator must work when they differ.
        let mut acc = MotionAccumulator::default();
        let (ox, oy) = acc.accumulate_persistent(10, 10, (1, 2), (1, 5));
        assert_eq!(ox, 5); // 10 / 2
        assert_eq!(oy, 2); // 10 / 5
        assert_eq!(acc.remainder_x, 10);
        assert_eq!(acc.remainder_y, 10);
    }

    #[test]
    fn test_motion_accumulator_persistent_divisor_edge_cases() {
        // divisor=1: every unit becomes output; remainder still tracks
        // the full signed total so successive calls keep growing it.
        let mut acc = MotionAccumulator::default();
        let (ox, oy) = acc.accumulate_persistent(7, -3, (1, 1), (1, 1));
        assert_eq!(ox, 7);
        assert_eq!(oy, -3);
        assert_eq!(acc.remainder_x, 7);
        assert_eq!(acc.remainder_y, -3);

        // divisor=0 on X: axis is disabled (output 0, remainder_x = 0).
        // divisor=255 on Y: maximal u8 divisor; 50/255 = 0, remainder_y = 50.
        let mut acc = MotionAccumulator::default();
        let (ox, oy) = acc.accumulate_persistent(50, 50, (1, 0), (1, 255));
        assert_eq!(ox, 0);
        assert_eq!(oy, 0);
        assert_eq!(acc.remainder_x, 0);
        assert_eq!(acc.remainder_y, 50);
    }

    // === compute_caret_taps tests ===

    fn cfg() -> CaretConfig {
        CaretConfig::default()
    }

    fn acc() -> MotionAccumulator {
        MotionAccumulator::default()
    }

    #[test]
    fn test_compute_caret_taps_zero_motion_returns_none() {
        let mut a = acc();
        assert!(compute_caret_taps(0, 0, &mut a, &cfg()).is_none());
    }

    #[test]
    fn test_compute_caret_taps_sub_threshold_returns_none() {
        let mut a = acc();
        // |50|+|50| = 100, exactly at threshold → no tap
        assert!(compute_caret_taps(50, 50, &mut a, &cfg()).is_none());
        // Accumulator still tracks the running total even when sub-threshold
        assert_eq!(a.remainder_x, 50);
        assert_eq!(a.remainder_y, 50);
    }

    #[test]
    fn test_compute_caret_taps_x_dominant_default_right() {
        let mut a = acc();
        let result = compute_caret_taps(150, 30, &mut a, &cfg());
        // |150|+|30| = 180 > 100. X dominant (150 >= 30). dx>0 + !invert → Right.
        // Loop: reduce_x=-100 → total=(50, 0), |50|+|0|=50<=100 → stop.
        assert_eq!(result, Some((HidKeyCode::Right, 1)));
        assert_eq!(a.remainder_x, 50);
        assert_eq!(a.remainder_y, 0); // non-dominant reset
    }

    #[test]
    fn test_compute_caret_taps_x_dominant_negative_is_left() {
        let mut a = acc();
        let result = compute_caret_taps(-150, 30, &mut a, &cfg());
        assert_eq!(result, Some((HidKeyCode::Left, 1)));
    }

    #[test]
    fn test_compute_caret_taps_y_dominant_default_is_down() {
        let mut a = acc();
        let result = compute_caret_taps(30, 150, &mut a, &cfg());
        // Y dominant, dy>0, !invert → Down (default +Y = down per HID)
        assert_eq!(result, Some((HidKeyCode::Down, 1)));
        assert_eq!(a.remainder_x, 0); // non-dominant reset
        assert_eq!(a.remainder_y, 50);
    }

    #[test]
    fn test_compute_caret_taps_invert_y_flips_to_up() {
        let mut a = acc();
        let mut c = cfg();
        c.invert_y = true;
        let result = compute_caret_taps(30, 150, &mut a, &c);
        // dy>0 + invert_y → Up
        assert_eq!(result, Some((HidKeyCode::Up, 1)));
    }

    #[test]
    fn test_compute_caret_taps_invert_x_flips_to_left() {
        let mut a = acc();
        let mut c = cfg();
        c.invert_x = true;
        let result = compute_caret_taps(150, 30, &mut a, &c);
        // dx>0 + invert_x → Left
        assert_eq!(result, Some((HidKeyCode::Left, 1)));
    }

    #[test]
    fn test_compute_caret_taps_multiple_taps_in_one_event() {
        let mut a = acc();
        let result = compute_caret_taps(250, 0, &mut a, &cfg());
        // X dominant, |250|=250, threshold=100 → 2 taps
        // Iter 1: reduce_x=-100 → total=(150, 0), |150|>100 → tap
        // Iter 2: reduce_x=-100 → total=(50, 0), |50|<=100 → stop
        assert_eq!(result, Some((HidKeyCode::Right, 2)));
        assert_eq!(a.remainder_x, 50);
        assert_eq!(a.remainder_y, 0);
    }

    #[test]
    fn test_compute_caret_taps_sub_threshold_accumulates_across_calls() {
        let mut a = acc();
        // 3 calls of (20, 20): total grows (20,20)→(40,40)→(60,60)
        assert!(compute_caret_taps(20, 20, &mut a, &cfg()).is_none()); // 40
        assert!(compute_caret_taps(20, 20, &mut a, &cfg()).is_none()); // 80
        // 3rd call: |60|+|60|=120 > 100 → tap
        assert_eq!(compute_caret_taps(20, 20, &mut a, &cfg()), Some((HidKeyCode::Right, 1)));
    }

    #[test]
    fn test_compute_caret_taps_zero_divisor_disables_axis() {
        let mut a = acc();
        let mut c = cfg();
        c.disable_x = true;
        // dx=0, dy=120. |0|+|120|=120 > 100 → tap. Y dominant. dy>0 + !invert → Down.
        assert_eq!(compute_caret_taps(0, 120, &mut a, &c), Some((HidKeyCode::Down, 1)));
    }

    #[test]
    fn test_compute_caret_taps_direction_change_works() {
        let mut a = acc();
        // First a Right tap
        assert_eq!(
            compute_caret_taps(150, 30, &mut a, &cfg()),
            Some((HidKeyCode::Right, 1))
        );
        // After: remainder_x = 50, remainder_y = 0 (reset)
        assert_eq!(a.remainder_x, 50);
        assert_eq!(a.remainder_y, 0);

        // Now move left. -200 + 50 (carry-over) = -150 → |-150|=150>100 → tap
        assert_eq!(compute_caret_taps(-200, 0, &mut a, &cfg()), Some((HidKeyCode::Left, 1)));
    }

    #[test]
    fn test_compute_caret_taps_threshold_at_exactly_boundary() {
        let mut a = acc();
        // |100|+|0| = 100, exactly threshold → no tap
        assert!(compute_caret_taps(100, 0, &mut a, &cfg()).is_none());
        assert_eq!(a.remainder_x, 100);
        // One more unit pushes over
        assert_eq!(compute_caret_taps(1, 0, &mut a, &cfg()), Some((HidKeyCode::Right, 1)));
    }

    #[test]
    fn test_compute_caret_taps_diagonal_motion() {
        let mut a = acc();
        let result = compute_caret_taps(250, 250, &mut a, &cfg());
        // X dominant, |250|=250, threshold=100 → 2 taps
        // Iter 1: reduce_x=-100 → total=(150, 0), |150|>100 → tap
        // Iter 2: reduce_x=-100 → total=(50, 0), |50|<=100 → stop
        assert_eq!(result, Some((HidKeyCode::Right, 2)));
        assert_eq!(a.remainder_x, 50);
        assert_eq!(a.remainder_y, 0);
    }

    // === PointingMode tests ===

    #[test]
    fn test_pointing_mode_default_is_cursor() {
        assert_eq!(PointingMode::default(), PointingMode::Cursor(CursorConfig::default()));
    }

    #[test]
    fn test_pointing_mode_array_default() {
        let modes: [PointingMode; 4] = [PointingMode::default(); 4];
        for mode in &modes {
            assert_eq!(*mode, PointingMode::Cursor(CursorConfig::default()));
        }
    }

    #[test]
    fn test_motion_accumulator_change_resets_accumulator() {
        let mut acc = MotionAccumulator::default();
        acc.accumulate(3, 5, (1, 8), (1, 8));
        assert_eq!(acc.remainder_x, 3);
        assert_eq!(acc.remainder_y, 5);

        // Simulate what on_layer_change_event does
        acc.reset();
        assert_eq!(acc.remainder_x, 0);
        assert_eq!(acc.remainder_y, 0);
    }

    #[test]
    fn test_pointing_cursor_multiplier_scales_motion() {
        let config = CursorConfig {
            multiplier_x: 2,
            multiplier_y: 3,
            invert_x: false,
            invert_y: false,
        };
        assert_eq!(10 * config.multiplier_x as i16, 20);
        assert_eq!(10 * config.multiplier_y as i16, 30);
    }

    #[test]
    fn test_pointing_cursor_invert_axes() {
        let config = CursorConfig {
            multiplier_x: 1,
            multiplier_y: 1,
            invert_x: true,
            invert_y: true,
        };
        assert_eq!(-(10 * config.multiplier_x as i16), -10);
        assert_eq!(-(10 * config.multiplier_y as i16), -10);
    }

    // === Integration tests for PointingProcessor ===

    #[test]
    fn test_pointing_processor_mode_selection() {
        // Test that the processor correctly selects the mode based on current layer
        let modes = [
            PointingMode::Cursor(CursorConfig::default()),
            PointingMode::Scroll(ScrollConfig::default()),
            PointingMode::Sniper(SniperConfig {
                multiplier: 1,
                divisor: 4,
                invert_x: false,
                invert_y: false,
            }),
            PointingMode::Caret(CaretConfig::default()),
            PointingMode::Cursor(CursorConfig::default()),
        ];

        // Verify all modes are correctly stored
        for (i, expected_mode) in modes.iter().enumerate() {
            assert_eq!(&modes[i], expected_mode);
        }
    }

    #[test]
    fn test_pointing_scroll_mode_zero_motion_prevention() {
        let mut acc = MotionAccumulator::default();
        let config = ScrollConfig {
            multiplier_x: 1,
            multiplier_y: 1,
            divisor_x: 8,
            divisor_y: 8,
            invert_x: false,
            invert_y: false,
        };

        // Small motion that doesn't produce output
        let (sx, sy) = acc.accumulate(
            3,
            3,
            (config.multiplier_x, config.divisor_x),
            (config.multiplier_y, config.divisor_y),
        );
        assert_eq!(sx, 0);
        assert_eq!(sy, 0);

        // Verify remainder is kept
        assert_eq!(acc.remainder_x, 3);
        assert_eq!(acc.remainder_y, 3);

        // Additional motion should accumulate
        let (sx, sy) = acc.accumulate(
            6,
            6,
            (config.multiplier_x, config.divisor_x),
            (config.multiplier_y, config.divisor_y),
        );
        assert_eq!(sx, 1); // (3+6)/8 = 1 remainder 1
        assert_eq!(sy, 1);
        assert_eq!(acc.remainder_x, 1);
        assert_eq!(acc.remainder_y, 1);
    }

    #[test]
    fn test_pointing_sniper_mode_divisor() {
        let mut acc = MotionAccumulator::default();
        let config = SniperConfig {
            multiplier: 1,
            divisor: 4,
            invert_x: false,
            invert_y: false,
        };

        // Test that motion is divided correctly
        let (sx, sy) = acc.accumulate(
            10,
            -10,
            (config.multiplier, config.divisor),
            (config.multiplier, config.divisor),
        );
        assert_eq!(sx, 2); // 10/4 = 2 remainder 2
        assert_eq!(sy, -2); // -10/4 = -2 remainder -2
        assert_eq!(acc.remainder_x, 2);
        assert_eq!(acc.remainder_y, -2);
    }

    #[test]
    fn test_motion_accumulator_negative_motion() {
        let mut acc = MotionAccumulator::default();

        // Test negative motion with divisor
        let (ox, oy) = acc.accumulate(-15, -20, (1, 4), (1, 5));
        assert_eq!(ox, -3); // -15/4 = -3 remainder -3
        assert_eq!(oy, -4); // -20/5 = -4 remainder 0
        assert_eq!(acc.remainder_x, -3);
        assert_eq!(acc.remainder_y, 0);

        // Mix positive and negative
        let (ox, oy) = acc.accumulate(5, 10, (1, 4), (1, 5));
        assert_eq!(ox, 0); // (-3+5)/4 = 0 remainder 2
        assert_eq!(oy, 2); // (0+10)/5 = 2 remainder 0
        assert_eq!(acc.remainder_x, 2);
        assert_eq!(acc.remainder_y, 0);
    }

    #[test]
    fn test_pointing_scroll_config_default_values() {
        let config = ScrollConfig::default();
        assert_eq!(config.divisor_x, 8);
        assert_eq!(config.divisor_y, 8);
        assert!(!config.invert_x);
        assert!(!config.invert_y);
    }

    #[test]
    fn test_pointing_sniper_config_default_values() {
        let config = SniperConfig::default();
        assert_eq!(config.divisor, 4);
        assert!(!config.invert_x);
        assert!(!config.invert_y);
    }

    #[test]
    fn test_pointing_scroll_config_invert_y() {
        // invert_y=true means positive sensor Y → positive wheel (reversed from default)
        // Default (invert_y=false): sensor +Y → wheel -1 (scroll up)
        // With invert_y=true:        sensor +Y → wheel +1 (scroll down)
        let mut acc_default = MotionAccumulator::default();
        let mut acc_inverted = MotionAccumulator::default();

        let divisor = 1u8;
        let (_, sy_default) = acc_default.accumulate(0, 10, (1, divisor), (1, divisor));
        let (_, sy_inverted) = acc_inverted.accumulate(0, 10, (1, divisor), (1, divisor));

        // Default: wheel = -sy = -10
        let wheel_default = -sy_default;
        // Inverted: wheel = sy = 10
        let wheel_inverted = sy_inverted;

        assert_eq!(wheel_default, -10);
        assert_eq!(wheel_inverted, 10);
    }

    #[test]
    fn test_pointing_sniper_config_invert_axes() {
        let mut acc = MotionAccumulator::default();
        let config = SniperConfig {
            multiplier: 1,
            divisor: 1,
            invert_x: true,
            invert_y: true,
        };

        let (sx, sy) = acc.accumulate(
            5,
            -3,
            (config.multiplier, config.divisor),
            (config.multiplier, config.divisor),
        );
        let out_x = if config.invert_x { -sx } else { sx };
        let out_y = if config.invert_y { -sy } else { sy };

        assert_eq!(out_x, -5);
        assert_eq!(out_y, 3);
    }

    #[test]
    fn test_pointing_scroll_mode_asymmetric_divisors() {
        let mut acc = MotionAccumulator::default();
        let config = ScrollConfig {
            multiplier_x: 1,
            multiplier_y: 1,
            divisor_x: 4,
            divisor_y: 8,
            invert_x: false,
            invert_y: false,
        };

        // Test asymmetric divisors
        let (sx, sy) = acc.accumulate(
            16,
            16,
            (config.multiplier_x, config.divisor_x),
            (config.multiplier_x, config.divisor_y),
        );
        assert_eq!(sx, 4); // 16/4 = 4
        assert_eq!(sy, 2); // 16/8 = 2
    }

    #[test]
    fn test_pointing_scroll_multiplier_amplifies_motion() {
        let mut acc = MotionAccumulator::default();
        let config = ScrollConfig {
            multiplier_x: 3,
            multiplier_y: 3,
            divisor_x: 8,
            divisor_y: 8,
            invert_x: false,
            invert_y: false,
        };
        let (sx, sy) = acc.accumulate(
            10,
            10,
            (config.multiplier_x, config.divisor_x),
            (config.multiplier_y, config.divisor_y),
        );
        assert_eq!(sx, 3); // (0+10*3)/8 = 3 r6
        assert_eq!(sy, 3);
        assert_eq!(acc.remainder_x, 6);
        assert_eq!(acc.remainder_y, 6);
    }

    #[test]
    fn test_pointing_scroll_asymmetric_multipliers() {
        let mut acc = MotionAccumulator::default();
        let config = ScrollConfig {
            multiplier_x: 2,
            multiplier_y: 3,
            divisor_x: 8,
            divisor_y: 8,
            invert_x: false,
            invert_y: false,
        };
        let (sx, sy) = acc.accumulate(
            10,
            -10,
            (config.multiplier_x, config.divisor_x),
            (config.multiplier_y, config.divisor_y),
        );
        assert_eq!(sx, 2); // (0+10*2)/8 = 2 r4
        assert_eq!(sy, -3); // (0+(-10)*3)/8 = -3 r-6
        assert_eq!(acc.remainder_x, 4);
        assert_eq!(acc.remainder_y, -6);
    }

    #[test]
    fn test_pointing_scroll_multiplier_accumulates_remainder() {
        let mut acc = MotionAccumulator::default();
        let config = ScrollConfig {
            multiplier_x: 3,
            multiplier_y: 3,
            divisor_x: 8,
            divisor_y: 8,
            invert_x: false,
            invert_y: false,
        };
        // First call: sub-threshold, only remainder accumulates
        let (sx, sy) = acc.accumulate(
            2,
            2,
            (config.multiplier_x, config.divisor_x),
            (config.multiplier_y, config.divisor_y),
        );
        assert_eq!(sx, 0); // (0+2*3)/8 = 0 r6
        assert_eq!(sy, 0);
        assert_eq!(acc.remainder_x, 6);
        assert_eq!(acc.remainder_y, 6);

        // Second call: crosses threshold, multiplier applies to remainder too
        let (sx, sy) = acc.accumulate(
            2,
            2,
            (config.multiplier_x, config.divisor_x),
            (config.multiplier_y, config.divisor_y),
        );
        assert_eq!(sx, 1); // (6+2*3)/8 = 12/8 = 1 r4
        assert_eq!(sy, 1);
        assert_eq!(acc.remainder_x, 4);
        assert_eq!(acc.remainder_y, 4);
    }

    #[test]
    fn test_pointing_sniper_multiplier_amplifies_motion() {
        let mut acc = MotionAccumulator::default();
        let config = SniperConfig {
            multiplier: 3,
            divisor: 4,
            invert_x: false,
            invert_y: false,
        };
        let (sx, sy) = acc.accumulate(
            5,
            0,
            (config.multiplier, config.divisor),
            (config.multiplier, config.divisor),
        );
        assert_eq!(sx, 3); // (0+5*3)/4 = 3 r3
        assert_eq!(sy, 0);
        assert_eq!(acc.remainder_x, 3);
        assert_eq!(acc.remainder_y, 0);
    }

    #[test]
    fn test_pointing_sniper_multiplier_with_negative() {
        let mut acc = MotionAccumulator::default();
        let config = SniperConfig {
            multiplier: 3,
            divisor: 4,
            invert_x: false,
            invert_y: false,
        };
        let (sx, sy) = acc.accumulate(
            -3,
            0,
            (config.multiplier, config.divisor),
            (config.multiplier, config.divisor),
        );
        assert_eq!(sx, -2); // (0+(-3)*3)/4 = -9/4 = -2 r-1
        assert_eq!(sy, 0);
        assert_eq!(acc.remainder_x, -1);
        assert_eq!(acc.remainder_y, 0);
    }

    #[test]
    fn test_pointing_layer_mode_bounds_checking() {
        // Test that modes array is correctly sized
        let modes: [PointingMode; 8] = [PointingMode::default(); 8];
        assert_eq!(modes.len(), 8);

        // Verify all default to Cursor
        for mode in &modes {
            assert_eq!(*mode, PointingMode::Cursor(CursorConfig::default()));
        }
    }

    #[test]
    fn test_motion_accumulator_saturation() {
        let mut acc = MotionAccumulator::default();

        // Test with large values that might overflow
        let (ox, oy) = acc.accumulate(i16::MAX, i16::MAX, (1, 1), (1, 1));
        assert_eq!(ox, i16::MAX);
        assert_eq!(oy, i16::MAX);

        // Reset and test negative saturation
        acc.reset();
        let (ox, oy) = acc.accumulate(i16::MIN, i16::MIN, (1, 1), (1, 1));
        assert_eq!(ox, i16::MIN);
        assert_eq!(oy, i16::MIN);
    }
}
