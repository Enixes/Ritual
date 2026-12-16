// Exercise the production bridge without requesting permission, capturing the
// screen, or touching a real vault. Pass --speech to use installed US English.
import AVFoundation
import Foundation
import Speech

private final class Response {
  let callback: (Data) -> Void
  init(_ callback: @escaping (Data) -> Void) { self.callback = callback }
}

@main
struct VoiceChecks {
  static func transcription(in folder: URL) async throws -> [String: Any] {
    let request = try JSONSerialization.data(withJSONObject: [
      "op": "transcribe", "language": "en_US", "folder": folder.path,
    ])
    let bytes: Data = await withCheckedContinuation { continuation in
      let receiver = Response { continuation.resume(returning: $0) }
      String(decoding: request, as: UTF8.self).withCString { request in
        invokeVoice(request, Unmanaged.passRetained(receiver).toOpaque()) { context, result in
          let receiver = Unmanaged<Response>.fromOpaque(context).takeRetainedValue()
          receiver.callback(Data(String(cString: result).utf8))
        }
      }
    }
    return try JSONSerialization.jsonObject(with: bytes) as! [String: Any]
  }

  static func main() async throws {
    guard #available(macOS 26, *) else {
      print("Skipping voice checks on this macOS version.")
      return
    }
    let files = FileManager.default
    let dir = files.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    try files.createDirectory(at: dir, withIntermediateDirectories: false)
    defer { try? files.removeItem(at: dir) }
    let url = dir.appendingPathComponent("audio.caf")
    do {
      let format = AVAudioFormat(standardFormatWithSampleRate: 16000, channels: 1)!
      let file = try AVAudioFile(forWriting: url, settings: format.settings)
      let buffer = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: 8000)!
      buffer.frameLength = 8000
      buffer.floatChannelData![0].initialize(repeating: 0, count: 8000)
      try file.write(from: buffer)
    }
    let silence = try await transcription(in: dir)
    precondition(silence["silent"] as? Bool == true, "Silence produced a note: \(silence)")
    print("Silent recording ignored")
    try files.removeItem(at: url)
    let missing = try await transcription(in: dir)
    precondition(missing["error"] != nil && missing["silent"] == nil)
    print("Unreadable recording reported for recovery")
    guard CommandLine.arguments.contains("--speech") else { return }
    guard await SpeechTranscriber.installedLocales.contains(Locale(identifier: "en_US")) else {
      throw NSError(domain: "Install English speech assets before running --speech", code: 1)
    }
    let speech = Process()
    speech.executableURL = URL(fileURLWithPath: "/usr/bin/say")
    speech.arguments = [
      "-o", url.path, "--data-format=LEI16@16000",
      "I want to try this layout for the weekly report.",
    ]
    try speech.run()
    speech.waitUntilExit()
    precondition(speech.terminationStatus == 0)
    let result = try await transcription(in: dir)
    let words = (result["text"] as? String ?? "").lowercased().split { !$0.isLetter }
    precondition(words.first == "i" && words.last == "report", "Missing words: \(result)")
    print("First and last words preserved. \(result["text"]!)")
  }
}
