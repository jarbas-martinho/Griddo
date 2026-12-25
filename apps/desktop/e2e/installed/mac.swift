// What a screen reader gets from a window, for mac.spec.ts: nothing else lets a test into the browser of macOS.
//
// It takes a line of JSON and answers with another. {"read": <process>} gives everything that the program shows, in
// order, and {"press": <number>} uses what had that number in the last answer.

import ApplicationServices
import Foundation

let asked = [
    kAXRoleAttribute, kAXSubroleAttribute, kAXDescriptionAttribute, kAXTitleAttribute, kAXValueAttribute,
    kAXEnabledAttribute, kAXTitleUIElementAttribute, kAXChildrenAttribute,
]
/// More than any step has. It only stops a window that would never end.
let most = 20_000

var seen: [AXUIElement] = []

func attributes(of element: AXUIElement) -> [AnyObject] {
    var values: CFArray?
    AXUIElementCopyMultipleAttributeValues(element, asked as CFArray, AXCopyMultipleAttributeOptions(), &values)
    let found = values as [AnyObject]? ?? []
    return found.count == asked.count ? found : asked.map { _ in NSNull() }
}

func words(_ value: AnyObject) -> String { (value as? String ?? "").trimmingCharacters(in: .whitespacesAndNewlines) }

/// Everything inside an element, each with the text that it shows when it has no name of its own.
func read(_ element: AXUIElement, into things: inout [[String: Any]]) -> String {
    guard things.count < most else { return "" }
    let found = attributes(of: element)
    let number = things.count
    seen.append(element)
    things.append([:])

    let inside = (found[7] as? [AXUIElement] ?? []).map { read($0, into: &things) }.filter { !$0.isEmpty }
    let role = words(found[0])
    var name = [words(found[2]), words(found[3])].first { !$0.isEmpty } ?? ""
    if name.isEmpty, CFGetTypeID(found[6]) == AXUIElementGetTypeID() {
        var label: [[String: Any]] = []
        let before = seen
        name = read(found[6] as! AXUIElement, into: &label)
        seen = before
    }
    let text = role == kAXStaticTextRole ? words(found[4]) : inside.joined(separator: " ")
    things[number] = [
        "number": number, "role": role, "subrole": words(found[1]), "name": name.isEmpty ? text : name,
        "value": (found[4] as? NSNumber)?.intValue ?? NSNull(), "enabled": found[5] as? Bool ?? true,
    ]
    return text.isEmpty ? name : text
}

func answer(_ line: String) -> Any {
    guard let request = try? JSONSerialization.jsonObject(with: Data(line.utf8)) as? [String: Int] else {
        return ["problem": "this is not a request: \(line)"]
    }
    guard AXIsProcessTrusted() else { return ["problem": "this Mac does not let the tests use its accessibility"] }
    if let process = request["read"] {
        seen = []
        var things: [[String: Any]] = []
        _ = read(AXUIElementCreateApplication(pid_t(process)), into: &things)
        return ["things": things]
    }
    if let number = request["press"], seen.indices.contains(number) {
        let result = AXUIElementPerformAction(seen[number], kAXPressAction as CFString)
        return result == .success ? [:] : ["problem": "it could not be pressed: \(result.rawValue)"]
    }
    return ["problem": "nothing has this number: \(line)"]
}

while let line = readLine() {
    let data = try JSONSerialization.data(withJSONObject: answer(line))
    FileHandle.standardOutput.write(data + Data("\n".utf8))
}
