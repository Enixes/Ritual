// Test the JSON bridge with synthetic notes. Add --model to exercise Apple Intelligence.
// swiftc -swift-version 5 -parse-as-library src-tauri/src/mac/Voice.swift src-tauri/src/mac/Listening.swift scripts/test-insights.swift -o /tmp/ritual-insights
import Foundation

private typealias Fields = [String: Any]

private final class Response {
  let continuation: CheckedContinuation<Data, Never>
  init(_ continuation: CheckedContinuation<Data, Never>) { self.continuation = continuation }
}

private func call(_ args: Fields) async throws -> Fields {
  let request = try JSONSerialization.data(withJSONObject: args)
  let bytes: Data = await withCheckedContinuation { continuation in
    let token = Unmanaged.passRetained(Response(continuation)).toOpaque()
    String(decoding: request, as: UTF8.self).withCString { request in
      invokeVoice(request, token) { context, result in
        let receiver = Unmanaged<Response>.fromOpaque(context).takeRetainedValue()
        receiver.continuation.resume(returning: Data(String(cString: result).utf8))
      }
    }
  }
  return try JSONSerialization.jsonObject(with: bytes) as! Fields
}

@main
struct InsightChecks {
  static func main() async throws {
    let status = try await call(["op": "insightsStatus"])
    let blank = try await call(["op": "analyzeNote", "text": " "])
    precondition(blank["error"] is String)
    precondition(status["available"] is Bool && status["reason"] is String)
    guard status["available"] as? Bool == true else {
      let reason = status["reason"] as? String ?? ""
      precondition(!reason.isEmpty && blank["error"] as? String == reason)
      print("Skipping model checks. \(reason)")
      return
    }
    print("Verified availability and empty note handling.")
    guard CommandLine.arguments.contains("--model") else { return }

    let note = "I need to send the weekly report by Friday. Remind me to call Rahul tomorrow morning."
    let typed = try await call(["op": "analyzeNote", "text": note, "voice": false])
    precondition(typed["cleaned"] as? String == "" && typed["topics"] is [String])
    let tasks = typed["tasks"] as? [[String: String]] ?? []
    precondition(tasks.contains { $0["due"] == "Friday" && $0["scheduled"] == "" })
    precondition(tasks.contains { $0["scheduled"] == "tomorrow morning" && $0["due"] == "" })
    for task in tasks {
      let evidence = task["evidence"]!
      precondition(note.contains(evidence))
      for date in [task["scheduled"]!, task["due"]!] where !date.isEmpty {
        precondition(evidence.contains(date))
      }
    }
    let idea = try await call([
      "op": "analyzeNote", "voice": true,
      "text": "I might try a new design for the weekly report someday.",
    ])
    precondition((idea["tasks"] as? [Fields])?.isEmpty == true)
    let summaries = [typed, idea].compactMap { $0["summary"] as? String }
    precondition(summaries.count == 2)
    let day = try await call(["op": "summarizeDay", "text": summaries.joined(separator: "\n")])
    precondition((day["summary"] as? String)?.isEmpty == false)
    print("Verified source quotes, deadlines, schedules, an idea without a task, and a daily recap.")
  }
}
