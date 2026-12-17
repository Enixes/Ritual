// Exercise the production drawing code using synthetic meter readings.
// No voice recording, screen capture, writing folder or model is needed.
import AppKit
import QuartzCore

@main
struct ListeningChecks {
  static let themes = ["warm-paper", "frosted-glass", "white-paper"]

  static func draw(_ columns: [ListeningInk], time: TimeInterval, dark: Bool, reduced: Bool = false)
    -> CGImage
  {
    let scale = 2
    let width = 178 * columns.count
    let context = CGContext(
      data: nil, width: width * scale, height: 76 * scale, bitsPerComponent: 8,
      bytesPerRow: 0, space: CGColorSpaceCreateDeviceRGB(),
      bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    context.translateBy(x: 0, y: 76 * CGFloat(scale))
    context.scaleBy(x: CGFloat(scale), y: -CGFloat(scale))
    NSGraphicsContext.saveGraphicsState()
    defer { NSGraphicsContext.restoreGraphicsState() }
    NSGraphicsContext.current = NSGraphicsContext(cgContext: context, flipped: true)
    context.setFillColor(NSColor(white: dark ? 0.27 : 0.88, alpha: 1).cgColor)
    context.fill(CGRect(x: 0, y: 0, width: width, height: 76))
    context.translateBy(x: 10, y: 10)
    for ink in columns {
      context.saveGState()
      context.setAlpha(ink.opacity(at: time, reduced: reduced))
      context.beginTransparencyLayer(auxiliaryInfo: nil)
      ink.draw(
        in: context, at: time, dark: dark, reduced: reduced, translucent: true, flourishes: true)
      context.endTransparencyLayer()
      context.restoreGState()
      context.translateBy(x: 178, y: 0)
    }
    return context.makeImage()!
  }

  static func pixels(_ ink: ListeningInk, at time: TimeInterval, reduced: Bool = false) -> Data {
    draw([ink], time: time, dark: false, reduced: reduced).dataProvider!.data! as Data
  }

  static func checkMotion() {
    for theme in themes {
      var quiet = ListeningInk(theme: theme, at: 0)
      precondition(quiet.phase == .starting)
      quiet.listen(average: -100, peak: -90, at: 0.1)
      precondition(quiet.phase == .listening)
      var loud = quiet
      loud.listen(average: -14, peak: -5, at: 0.6)
      precondition(pixels(quiet, at: 0.6) != pixels(loud, at: 0.6))
      precondition(pixels(quiet, at: 0.6, reduced: true) == pixels(loud, at: 0.8, reduced: true))
      loud.transition(.writing, at: 1)
      loud.listen(average: -5, peak: -2, at: 1.1)
      precondition(loud.phase == .writing)
      var note = loud
      note.transition(.init(result: "Saved"), at: 1.3)
      loud.transition(.init(result: "Task added"), at: 1.3)
      precondition(loud.phase == .task && note.phase == .note)
      precondition(pixels(note, at: 2.25) != pixels(loud, at: 2.25))
      precondition(pixels(note, at: 1.3, reduced: true) == pixels(note, at: 2.2, reduced: true))
      precondition(loud.opacity(at: 2.2, reduced: false) == 1)
      precondition(loud.opacity(at: 3.2, reduced: false) == 0)
      for result in ["", "Mic unavailable", "Draft in Ritual", "Test complete", "Try again"] {
        var other = quiet
        other.transition(.init(result: result), at: 1)
        precondition(other.phase.isFinal && !other.phase.isSaved)
      }
    }
  }

  static func checkPosition() {
    for frame in [
      CGRect(x: 0, y: 42, width: 1512, height: 900),
      CGRect(x: -1920, y: -300, width: 1920, height: 1080),
    ] {
      for x in [frame.minX, frame.midX, frame.maxX - 1] {
        for y in [frame.minY, frame.midY, frame.maxY - 1] {
          let p = CGPoint(x: x, y: y)
          let rect = CGRect(
            origin: ListeningInk.origin(beside: p, in: frame), size: ListeningInk.size)
          precondition(frame.contains(rect) && !rect.contains(p))
        }
      }
    }
  }

  @available(macOS 26, *)
  @MainActor static func showPanel() async throws {
    NSApplication.shared.setActivationPolicy(.prohibited)
    let panel = ListeningPanel()
    let frame = NSScreen.main!.visibleFrame
    let origin = ListeningInk.origin(
      beside: CGPoint(x: frame.maxX - 32, y: frame.maxY - 48), in: frame)
    precondition(panel.ignoresMouseEvents && !panel.canBecomeKey && !panel.canBecomeMain)
    let previous = NSWorkspace.shared.frontmostApplication?.processIdentifier
    for (i, outcome) in ["Saved", "Task added"].enumerated() {
      panel.prepare(at: origin, theme: themes[i], flourishes: true)
      panel.begin()
      for frame in 0..<60 {
        try await Task.sleep(for: .milliseconds(33))
        let peak = Float(-29 + 20 * sin(Double(frame) * 0.37))
        panel.listen(average: peak - 8, peak: peak)
        if frame > 10 {
          precondition(panel.isVisible && !panel.isKeyWindow && panel.alphaValue > 0.95)
        }
      }
      panel.writing()
      try await Task.sleep(for: .milliseconds(480))
      panel.finish(outcome)
      // Begin a new capture while the previous confirmation is still visible.
      try await Task.sleep(for: .milliseconds(i == 0 ? 1250 : 2200))
    }
    precondition(!panel.isVisible)
    let sameApp = previous == NSWorkspace.shared.frontmostApplication?.processIdentifier
    print(
      "Panel stayed nonactivating, survived an immediate restart and dismissed. Same front app: \(sameApp)."
    )
  }

  @MainActor static func main() async throws {
    checkMotion()
    checkPosition()
    print("Verified microphone response, status transitions, reduced motion and pointer placement.")
    if #available(macOS 26, *), CommandLine.arguments.contains("--panel") {
      try await showPanel()
    }
    if CommandLine.arguments.contains("--frames") {
      for (i, phase) in [
        ListeningInk.Phase.listening, .writing, .note, .task, .issue("Allow microphone"),
      ].enumerated() {
        let columns = themes.map { theme -> ListeningInk in
          var ink = ListeningInk(theme: theme, at: 0)
          ink.listen(average: -32, peak: -24, at: 0.12)
          ink.listen(average: -16, peak: -6, at: phase == .listening ? 1.2 : 0.34)
          if phase != .listening { ink.transition(phase, at: 0.56) }
          return ink
        }
        let image = draw(columns, time: 1.2, dark: i == 1 || i == 3)
        try NSBitmapImageRep(cgImage: image).representation(using: .png, properties: [:])!.write(
          to: URL(fileURLWithPath: "/private/tmp/ritual-ink-\(i).png"))
      }
    }
  }
}
