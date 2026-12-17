import AppKit
import QuartzCore

// One timeline per hold. Keep drawing independent of the microphone callback
// so a slow meter, a quick release or a late disk write never drives the frame rate.
struct ListeningInk {
  enum Phase: Equatable {
    case starting, listening, writing, note, task, test, quiet
    case issue(String)

    init(result: String) {
      switch result {
      case "Saved": self = .note
      case "Task added": self = .task
      case "Test complete": self = .test
      case "": self = .quiet
      default: self = .issue(result)
      }
    }

    var label: String {
      switch self {
      case .starting: "Starting…"
      case .listening: "Listening"
      case .writing: "Writing…"
      case .note: "Note saved"
      case .task: "Task added"
      case .test: "Test complete"
      case .quiet: ""
      case .issue(let text): text
      }
    }

    var isSaved: Bool { self == .note || self == .task }
    var isFinal: Bool {
      switch self {
      case .starting, .listening, .writing: false
      default: true
      }
    }
  }

  static let size = CGSize(width: 158, height: 56)
  static let corner: CGFloat = 18
  let theme: String
  let started: TimeInterval
  private(set) var phase = Phase.starting
  private(set) var changed: TimeInterval
  private var previous = Phase.starting
  private var sampled: TimeInterval
  private var level: CGFloat = 0
  // A short trail of meter values only. No samples of the recording leave the recorder.
  private var trail = [(time: TimeInterval, level: CGFloat)]()

  init(theme: String, at time: TimeInterval) {
    self.theme = theme
    started = time
    sampled = time
    changed = time
  }

  // Echo the attack of a syllable quickly and let the ink relax more slowly.
  mutating func listen(average: Float, peak: Float, at time: TimeInterval) {
    guard phase == .starting || phase == .listening else { return }
    if phase == .starting { transition(.listening, at: time) }
    let db = 0.8 * average + 0.2 * peak
    let input = CGFloat(min(1, max(0, (db + 53) / 40)))
    let tau = input > level ? 0.043 : 0.155
    level += (input - level) * (1 - exp(-(time - sampled) / tau))
    sampled = time
    trail.removeAll { time - $0.time > 0.55 }
    trail.append((time, level))
  }

  mutating func transition(_ next: Phase, at time: TimeInterval) {
    guard !phase.isFinal, phase != next else { return }
    // Skip labels that didn't have time to arrive on a very short hold.
    if phase == .starting && time - changed < 0.14 {
      previous = .quiet
    } else if time - changed > 0.12 {
      previous = phase
    }
    changed = time
    phase = next
  }

  var lifetime: TimeInterval {
    switch phase {
    case .quiet: 0.16
    case .issue: 2.5
    default: 1.85
    }
  }

  func opacity(at time: TimeInterval, reduced: Bool) -> CGFloat {
    if reduced { return phase == .quiet ? 0 : 1 }
    let entry = ease((time - started) / 0.17)
    guard phase.isFinal else { return entry }
    return entry * ease((lifetime - (time - changed)) / min(0.34, lifetime))
  }

  private func ease(_ value: CGFloat) -> CGFloat {
    let p = min(1, max(0, value))
    return p * p * (3 - 2 * p)
  }

  private struct Palette {
    let paper, ink, pen, marker: NSColor

    init(theme: String, dark: Bool) {
      func rgb(_ value: Int) -> NSColor {
        NSColor(
          srgbRed: CGFloat(value >> 16) / 255, green: CGFloat(value >> 8 & 255) / 255,
          blue: CGFloat(value & 255) / 255, alpha: 1)
      }
      switch theme {
      case "white-paper":
        paper = .white
        ink = rgb(0x192A46)
        pen = rgb(0x265595)
        marker = rgb(0x8EB9F2)
      case "frosted-glass":
        paper = rgb(dark ? 0x202941 : 0xEEF4FF)
        ink = rgb(dark ? 0xF1F5FF : 0x162242)
        pen = rgb(dark ? 0xB59AFF : 0x5E42DF)
        marker = rgb(dark ? 0x7FAAFF : 0x527DFF)
      default:
        paper = rgb(dark ? 0x25231F : 0xFCF9F2)
        ink = rgb(dark ? 0xF5ECDC : 0x302D28)
        pen = rgb(dark ? 0xECA28B : 0xA14834)
        marker = rgb(dark ? 0xECB561 : 0xE6A434)
      }
    }
  }

  // Coordinates are in points with the origin at the top left.
  func draw(
    in ctx: CGContext, at time: TimeInterval, dark: Bool, reduced: Bool,
    translucent: Bool, flourishes: Bool
  ) {
    let colors = Palette(theme: theme, dark: dark)
    let glass = theme == "frosted-glass" && translucent
    let fine = theme == "white-paper"
    let bounds = CGRect(origin: .zero, size: Self.size)
    let radius = Self.corner
    ctx.saveGState()
    defer { ctx.restoreGState() }
    let paper = CGPath(
      roundedRect: bounds.insetBy(dx: 0.5, dy: 0.5),
      cornerWidth: radius, cornerHeight: radius, transform: nil)
    ctx.addPath(paper)
    ctx.setFillColor(colors.paper.withAlphaComponent(glass ? 0.69 : 1).cgColor)
    ctx.setStrokeColor(
      (glass ? NSColor.white : colors.ink).withAlphaComponent(glass ? 0.44 : 0.15).cgColor)
    ctx.setLineWidth(0.8)
    ctx.drawPath(using: .fillStroke)

    let age = time - started
    let elapsed = time - changed
    // Each gesture picks up the pen at a slightly different angle.
    let motion = reduced ? 0 : age + started.truncatingRemainder(dividingBy: 6.28)
    let reveal = reduced ? 1 : ease(age / 0.38)
    let voice = reduced ? 0 : level * exp(-max(0, time - sampled - 0.04) / 0.12)
    let landed = phase.isSaved ? (reduced ? 1 : ease(elapsed / 0.42)) : 0
    let accent = phase.isSaved ? (reduced ? 1 : ease((elapsed - 0.18) / 0.34)) : 0
    let writing = phase == .writing && !reduced
    let problem: Bool
    if case .issue = phase { problem = true } else { problem = false }
    let breathe = flourishes && !reduced && !phase.isFinal ? 0.55 * sin(motion * 3.6) : 0
    let radiusX: CGFloat = phase == .task ? 12.1 : 11.2
    let radiusY: CGFloat = phase == .task ? 12.0 : 14.1

    // The loose overshoot at the top and the tilted return stroke come from
    // the same pen gesture as the circles drawn in Ritual's page margins.
    func loop(_ p: CGFloat) -> CGPoint {
      let a = -0.93 - p * (2 * .pi + 0.91 * (1 - landed))
      let x = cos(a)
      let y = sin(a)
      let flex = 0.55 * sin(3 * a + 0.4) + 0.36 * cos(2 * a - 1)
      let energy = voice * (2.9 + 2.45 * sin(3 * a - motion * 8) + 1.6 * cos(5 * a + motion * 6.4))
      let r = 14.6 + flex + energy + breathe + (p - 0.5) * 2.65
      let sx = (x - 0.12 * y) * (r + 0.7)
      let sy = y * (r - 0.4) + 0.5 * x
      if landed == 0 { return CGPoint(x: sx, y: sy) }
      // Follow the same nib around four rounded corners as the loop settles.
      let corner = 1 / pow(pow(x, 8) + pow(y, 8), 0.125)
      let bx = x * corner * radiusX + 0.66 * y + 0.31 * sin(3 * a)
      let by = y * corner * radiusY - 1.0 * x + 0.34 * cos(4 * a)
      return CGPoint(x: sx + (bx - sx) * landed, y: sy + (by - sy) * landed)
    }

    ctx.saveGState()
    ctx.translateBy(x: 29, y: 28)
    let nib: CGFloat = fine ? 1.32 : 1.83
    if !fine {
      stroke(
        ctx, colors.marker.withAlphaComponent(0.39 + 0.27 * voice),
        4.1 + voice * 1.9, to: min(1, reveal * 1.5)
      ) { t in
        let pt = loop(0.35 + t * 0.39)
        return CGPoint(x: pt.x - 0.6, y: pt.y + 0.7)
      }
    }
    stroke(ctx, colors.pen, nib + 0.7 * voice, to: reveal, path: loop)
    if flourishes && voice > 0.14 {
      stroke(ctx, colors.pen.withAlphaComponent(min(0.63, voice - 0.14)), 1.15) { t in
        let point = loop(t * 0.64 + 0.21)
        return CGPoint(x: point.x * 0.84 + 1.6, y: point.y * 0.86 - 0.7)
      }
    }
    if writing {
      let p = (elapsed / 1.04).truncatingRemainder(dividingBy: 1)
      let tip = loop(p)
      let lift = ease(p / 0.13) * ease((1 - p) / 0.09)
      ctx.setFillColor(colors.ink.withAlphaComponent(lift).cgColor)
      ctx.fillEllipse(in: CGRect(x: tip.x - 2, y: tip.y - 2, width: 4, height: 4))
    }

    if problem {
      stroke(ctx, colors.ink, 2.4) { t in CGPoint(x: 1 - t * 1.5, y: -7 + t * 9) }
      ctx.setFillColor(colors.ink.cgColor)
      ctx.fillEllipse(in: CGRect(x: -2.7, y: 4.2, width: 3.3, height: 3.3))
    } else {
      let task = phase == .task
      let scale = 1.0 - (task ? 0.45 : 0.19) * landed
      ctx.saveGState()
      ctx.translateBy(x: 0, y: task ? 0 : -2.4 * landed)
      ctx.scaleBy(x: scale, y: scale)
      ctx.setAlpha(task ? 1 - min(1, landed * 1.7) : 1)
      littleR(ctx, colors, fine: fine)
      ctx.restoreGState()
      if task {
        stroke(ctx, colors.ink, 2.9, to: accent) { p in
          if p < 0.3 {
            let t = p / 0.3
            return CGPoint(x: -7 + 5.7 * t, y: 0.3 + 6.6 * t)
          }
          let t = (p - 0.3) / 0.7
          return CGPoint(x: -1.3 + 17.6 * t, y: 6.9 - 27 * t + 6.6 * t * t)
        }
      } else if phase == .note {
        stroke(ctx, colors.ink, 1.45, to: accent) { t in
          CGPoint(x: -6.4 + 13 * t, y: 7.8 - 1.5 * t + 0.35 * sin(t * 5))
        }
      }
      if phase.isSaved && flourishes && !reduced {
        let spark = ease((elapsed - 0.31) / 0.18)
        let fade = 1 - ease((elapsed - 0.52) / 0.32)
        for a in [-1.2, -0.67, -0.14] {
          stroke(ctx, colors.pen.withAlphaComponent(fade), 1.5, to: spark) { t in
            let d = 4 + 4.1 * t + (1 - fade) * 1.6
            return CGPoint(x: 14 + d * cos(a), y: -13 + d * sin(a))
          }
        }
      }
    }
    ctx.restoreGState()

    let mix = reduced ? 1 : ease((elapsed - 0.06) / 0.17)
    let baseline: CGFloat = 38.5
    let x: CGFloat = 56
    // The sound trace and the final highlighter share the same baseline.
    let wave = voice * (1 - landed)
    let width = 74 + 10 * landed
    var sample = 0
    func amplitude(_ t: CGFloat) -> CGFloat {
      if reduced || phase != .listening { return wave }
      let moment = time - 0.41 * (1 - t)
      while sample + 1 < trail.count && trail[sample + 1].time <= moment { sample += 1 }
      guard sample < trail.count, moment >= trail[sample].time else { return wave * 0.32 }
      let a = trail[sample]
      guard sample + 1 < trail.count else { return wave }
      let b = trail[sample + 1]
      let mix = ease((moment - a.time) / max(0.001, b.time - a.time))
      return 0.32 * wave + 0.68 * (a.level + mix * (b.level - a.level))
    }
    stroke(
      ctx, colors.pen.withAlphaComponent(1 - accent), (fine ? 1.1 : 1.5) + wave * 0.5,
      to: reveal
    ) { t in
      let shape = sin(.pi * t) * (sin(t * 25 - motion * 9) + 0.42 * cos(t * 43 - motion * 13))
      let idle = writing ? 0.85 * ease(elapsed / 0.18) : 0.0
      return CGPoint(
        x: x + t * width,
        y: baseline + (idle + 4.3 * amplitude(t)) * shape + 0.8 * cos(4.6 * t + 0.4))
    }
    if phase.isSaved {
      stroke(ctx, colors.marker.withAlphaComponent(fine ? 0.6 : 0.72), fine ? 3 : 6.6, to: accent) {
        t in
        CGPoint(x: x - 1.5 + (width + 3) * t, y: baseline + 1.3 - 2.6 * t - 1.2 * sin(3.2 * t))
      }
      stroke(ctx, colors.pen, 1.1, to: accent) { t in
        CGPoint(x: x + width * t, y: baseline + 1.6 - 1.7 * t - 0.9 * sin(4.4 * t))
      }
    }
    func caption(_ text: String, opacity: CGFloat, shift: CGFloat) {
      guard !text.isEmpty, opacity > 0 else { return }
      let font = NSFont.systemFont(ofSize: 16, weight: .medium)
      var face =
        NSFont(descriptor: font.fontDescriptor.withDesign(.serif) ?? font.fontDescriptor, size: 16)
        ?? font
      let label = text as NSString
      let length = label.size(withAttributes: [.font: face]).width
      if length > 92 {
        face = NSFont.systemFont(ofSize: min(13, 92 / length * 16), weight: .medium)
      }
      let attrs: [NSAttributedString.Key: Any] = [
        .font: face, .foregroundColor: colors.ink.withAlphaComponent(opacity),
      ]
      let size = label.size(withAttributes: attrs)
      label.draw(at: NSPoint(x: x, y: 22 - size.height / 2 + shift), withAttributes: attrs)
    }
    if previous != phase && !reduced {
      let lift = ease(elapsed / 0.12)
      caption(previous.label, opacity: 1 - lift, shift: -lift * 4)
    }
    caption(phase.label, opacity: mix, shift: 4 * (1 - mix))
  }

  // Trace the connected downstroke and trailing flourish of little-r.svg.
  private func littleR(_ ctx: CGContext, _ colors: Palette, fine: Bool) {
    ctx.saveGState()
    defer { ctx.restoreGState() }
    ctx.translateBy(x: -14.45, y: -13.6)
    ctx.scaleBy(x: 0.078, y: 0.078)
    ctx.setLineCap(.round)
    ctx.setLineJoin(.round)
    ctx.setStrokeColor(colors.marker.withAlphaComponent(0.75).cgColor)
    ctx.setLineWidth(38)
    ctx.move(to: CGPoint(x: 83, y: 149))
    ctx.addQuadCurve(to: CGPoint(x: 175, y: 105), control: CGPoint(x: 125, y: 118))
    ctx.strokePath()
    ctx.setStrokeColor(colors.ink.cgColor)
    ctx.setLineWidth(fine ? 19 : 23)
    ctx.move(to: CGPoint(x: 64, y: 239))
    ctx.addCurve(
      to: CGPoint(x: 161, y: 128), control1: CGPoint(x: 91, y: 246),
      control2: CGPoint(x: 145, y: 171))
    ctx.addLine(to: CGPoint(x: 118, y: 230))
    ctx.addQuadCurve(to: CGPoint(x: 207, y: 133), control: CGPoint(x: 176, y: 134))
    ctx.addCurve(
      to: CGPoint(x: 306, y: 157), control1: CGPoint(x: 229, y: 132),
      control2: CGPoint(x: 178, y: 242))
    ctx.strokePath()
  }

  // Sample a continuous pen stroke. Pulling the two edges in at the start
  // and the pen lift gives the line a changing pressure and a tapered tip.
  private func stroke(
    _ ctx: CGContext, _ color: NSColor, _ width: CGFloat, to end: CGFloat = 1,
    path: (CGFloat) -> CGPoint
  ) {
    guard end > 0 else { return }
    let steps = max(2, Int(94 * end))
    var previous = path(0)
    var other: [CGPoint] = []
    other.reserveCapacity(steps + 1)
    for i in 0...steps {
      let t = end * CGFloat(i) / CGFloat(steps)
      let point = path(t)
      let next = i == steps ? point : path(t + end / CGFloat(steps))
      let dx = next.x - previous.x
      let dy = next.y - previous.y
      let pressure = 0.87 + 0.18 * sin(9 * t) + 0.07 * cos(17 * t)
      let taper = 0.42 + 0.58 * min(1, min(t * 10, (end - t) * 12))
      let d = width * 0.5 * pressure * taper / max(0.001, hypot(dx, dy))
      let edge = CGPoint(x: point.x - d * dy, y: point.y + d * dx)
      if i == 0 { ctx.move(to: edge) } else { ctx.addLine(to: edge) }
      other.append(CGPoint(x: point.x + d * dy, y: point.y - d * dx))
      previous = point
    }
    for point in other.reversed() { ctx.addLine(to: point) }
    ctx.closePath()
    ctx.setFillColor(color.cgColor)
    ctx.fillPath()
  }
}

extension ListeningInk {
  // Keep the cursor clear, including at a Dock, a menu bar or a display seam.
  static func origin(beside pointer: CGPoint, in visible: CGRect) -> CGPoint {
    let right = pointer.x + 15
    let below = pointer.y - 12 - size.height
    let x = right + size.width <= visible.maxX ? right : pointer.x - 15 - size.width
    let y = below >= visible.minY ? below : pointer.y + 12
    return CGPoint(
      x: max(visible.minX, min(x, visible.maxX - size.width)),
      y: max(visible.minY, min(y, visible.maxY - size.height)))
  }
}

@available(macOS 26, *)
@MainActor final class ListeningPanel: NSPanel {
  private final class Canvas: NSView {
    var ink = ListeningInk(theme: "", at: 0)
    var time: TimeInterval = 0
    var reduced = false
    var translucent = false
    var flourishes = false

    override var isFlipped: Bool { true }
    override func draw(_ rect: NSRect) {
      guard let context = NSGraphicsContext.current?.cgContext else { return }
      let dark = effectiveAppearance.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua
      ink.draw(
        in: context, at: time, dark: dark, reduced: reduced, translucent: translucent,
        flourishes: flourishes)
    }
  }

  private let canvas = Canvas(frame: CGRect(origin: .zero, size: ListeningInk.size))
  private let glass = NSVisualEffectView(frame: CGRect(origin: .zero, size: ListeningInk.size))
  private var frames: CADisplayLink?
  private var dismissal: DispatchWorkItem?

  override var canBecomeKey: Bool { false }
  override var canBecomeMain: Bool { false }

  init() {
    super.init(
      contentRect: canvas.bounds, styleMask: [.borderless, .nonactivatingPanel],
      backing: .buffered, defer: false)
    isOpaque = false
    backgroundColor = .clear
    hasShadow = true
    animationBehavior = .none
    hidesOnDeactivate = false
    level = .statusBar
    collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .ignoresCycle]
    ignoresMouseEvents = true
    glass.blendingMode = .behindWindow
    glass.material = .popover
    glass.state = .active
    glass.maskImage = NSImage(size: ListeningInk.size, flipped: false) { rect in
      NSColor.black.setFill()
      NSBezierPath(
        roundedRect: rect.insetBy(dx: 0.5, dy: 0.5), xRadius: ListeningInk.corner,
        yRadius: ListeningInk.corner
      ).fill()
      return true
    }
    contentView?.addSubview(glass)
    contentView?.addSubview(canvas)
    canvas.setAccessibilityElement(true)
    canvas.setAccessibilityRole(.staticText)
    NSWorkspace.shared.notificationCenter.addObserver(
      self, selector: #selector(displayOptionsChanged),
      name: NSWorkspace.accessibilityDisplayOptionsDidChangeNotification, object: nil)
  }

  func prepare(at origin: CGPoint, theme: String, flourishes: Bool) {
    dismissal?.cancel()
    dismissal = nil
    stopDrawing()
    setFrameOrigin(origin)
    canvas.ink = ListeningInk(theme: theme, at: CACurrentMediaTime())
    canvas.flourishes = flourishes
    displayOptionsChanged()
  }

  @objc private func displayOptionsChanged() {
    let workspace = NSWorkspace.shared
    canvas.reduced = workspace.accessibilityDisplayShouldReduceMotion
    canvas.translucent =
      canvas.ink.theme == "frosted-glass" && !workspace.accessibilityDisplayShouldReduceTransparency
    glass.isHidden = !canvas.translucent
    if isVisible { showPhase() }
  }

  func begin() {
    // The audio device can take a moment to open on the first hold.
    canvas.ink = ListeningInk(theme: canvas.ink.theme, at: CACurrentMediaTime())
    showPhase()
  }

  private func showPhase() {
    canvas.setAccessibilityLabel(canvas.ink.phase.label)
    refresh()
    if !isVisible { orderFrontRegardless() }
    if canvas.reduced {
      frames?.invalidate()
      frames = nil
    } else if frames == nil {
      let link = canvas.displayLink(target: self, selector: #selector(refresh))
      link.preferredFrameRateRange = CAFrameRateRange(minimum: 30, maximum: 60, preferred: 60)
      link.add(to: .main, forMode: .common)
      frames = link
    }
  }

  @objc private func refresh() {
    let now = CACurrentMediaTime()
    canvas.time = now
    let opacity = canvas.ink.opacity(at: now, reduced: canvas.reduced)
    // Keep the opening frame visible to AppKit's display-link scheduler.
    let alpha = canvas.ink.phase.isFinal ? opacity : max(0.04, opacity)
    if alphaValue != alpha { alphaValue = alpha }
    canvas.needsDisplay = true
  }

  func listen(average: Float, peak: Float) {
    let previous = canvas.ink.phase
    canvas.ink.listen(average: average, peak: peak, at: CACurrentMediaTime())
    if previous != canvas.ink.phase { showPhase() }
  }

  func writing() {
    canvas.ink.transition(.writing, at: CACurrentMediaTime())
    showPhase()
  }

  func finish(_ result: String) {
    guard !canvas.ink.phase.isFinal else { return }
    canvas.ink.transition(.init(result: result), at: CACurrentMediaTime())
    if canvas.ink.phase == .quiet && canvas.reduced {
      stopDrawing()
      return
    }
    showPhase()
    // Hide even if the panel is occluded and the display link is paused.
    let work = DispatchWorkItem { [weak self] in self?.stopDrawing() }
    dismissal = work
    DispatchQueue.main.asyncAfter(deadline: .now() + canvas.ink.lifetime, execute: work)
  }

  private func stopDrawing() {
    frames?.invalidate()
    frames = nil
    if isVisible { orderOut(nil) }
  }
}
