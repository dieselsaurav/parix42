// Record what macOS does with the keyboard's calibration sweep (the "Ptr cal"
// key, User15): for each burst of pointer movement, how far the pointer went
// and for how long. The pointer is put back at the left of the screen
// whenever it nears the right edge, mid-burst too, and after each burst; the
// distance is summed across those jumps. Run it, press the key, keep your
// hands off every pointer.
//   swift scripts/ptrcal.swift [seconds, default 60]
import Foundation
import CoreGraphics
let secs = Double(CommandLine.arguments.count > 1 ? CommandLine.arguments[1] : "60") ?? 60
let end = Date().addingTimeInterval(secs)
let bounds = CGDisplayBounds(CGMainDisplayID())
let home = CGPoint(x: bounds.minX + 40, y: bounds.midY)
let turn = bounds.minX + bounds.width * 0.6
func pos() -> CGPoint { CGEvent(source: nil)?.location ?? .zero }
// After a warp macOS ignores the real pointer for a quarter of a second by
// default; a burst that was turned back mid-way lost that much of itself.
let src = CGEventSource(stateID: .combinedSessionState)
src?.localEventsSuppressionInterval = 0
CGWarpMouseCursorPosition(home)
usleep(300_000)
var last = pos()
var moving = false
var t0 = Date(), tLast = Date()
var sum = 0.0, n = 0, warps = 0
print("screen \(Int(bounds.width)) wide; home x \(Int(home.x)); turns back at \(Int(turn))")
while Date() < end {
    let p = pos()
    let now = Date()
    if p != last {
        if !moving { moving = true; t0 = now; sum = 0; warps = 0 }
        sum += Double(p.x - last.x)
        last = p; tLast = now
        if p.x > turn {
            CGWarpMouseCursorPosition(CGPoint(x: home.x, y: p.y))
            warps += 1
            last = pos()
        }
    } else if moving && now.timeIntervalSince(tLast) > 0.25 {
        moving = false
        n += 1
        print(String(format: "burst %2d  dx %9.1f  ms %6.0f  warps %d", n, sum,
                     tLast.timeIntervalSince(t0) * 1000, warps))
        fflush(stdout)
        CGWarpMouseCursorPosition(home)
        usleep(150_000)
        last = pos()
    }
    usleep(1000)
}
print("done")
