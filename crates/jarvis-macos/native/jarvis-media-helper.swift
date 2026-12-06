import Foundation
import AppKit
import ApplicationServices
import CoreAudio
import Darwin

typealias GetNowPlayingInfo = @convention(c) (DispatchQueue, @escaping @convention(block) (CFDictionary?) -> Void) -> Void
typealias GetNowPlayingPID = @convention(c) (DispatchQueue, @escaping @convention(block) (Int32) -> Void) -> Void
typealias SendCommand = @convention(c) (UInt32, CFDictionary?) -> Bool
typealias GetLocalOrigin = @convention(c) () -> OpaquePointer?
typealias SendCommandToApp = @convention(c) (UInt32, CFDictionary?, OpaquePointer?, CFString, UInt32, DispatchQueue, @escaping @convention(block) (Int32, CFArray?) -> Void) -> Bool
typealias SetElapsedTime = @convention(c) (Double) -> Void

let frameworkPath = "/System/Library/PrivateFrameworks/MediaRemote.framework/MediaRemote"
guard let framework = dlopen(frameworkPath, RTLD_NOW) else {
    fputs("MediaRemote framework is unavailable\n", stderr)
    exit(2)
}

func symbol<T>(_ name: String, as type: T.Type) -> T? {
    guard let pointer = dlsym(framework, name) else { return nil }
    return unsafeBitCast(pointer, to: T.self)
}

func nowPlayingInfo() -> [String: Any] {
    guard let getInfo = symbol("MRMediaRemoteGetNowPlayingInfo", as: GetNowPlayingInfo.self) else { return [:] }
    let semaphore = DispatchSemaphore(value: 0)
    var result: [String: Any] = [:]
    getInfo(DispatchQueue.global(qos: .userInitiated)) { info in
        if let info {
            let dictionary = info as NSDictionary
            for case let key as String in dictionary.allKeys {
                if let value = dictionary[key] { result[key] = value }
            }
        }
        semaphore.signal()
    }
    _ = semaphore.wait(timeout: .now() + 0.6)
    return result
}

func nowPlayingPID(timeout: TimeInterval = 0.25) -> pid_t {
    guard let getPID = symbol("MRMediaRemoteGetNowPlayingApplicationPID", as: GetNowPlayingPID.self) else { return 0 }
    let semaphore = DispatchSemaphore(value: 0)
    var result: Int32 = 0
    getPID(DispatchQueue.global(qos: .userInitiated)) { pid in
        result = pid
        semaphore.signal()
    }
    _ = semaphore.wait(timeout: .now() + timeout)
    return result
}

func knownMusicApps() -> [NSRunningApplication] {
    NSWorkspace.shared.runningApplications.filter { app in
        guard app.activationPolicy == .regular else { return false }
        let bundle = (app.bundleIdentifier ?? "").lowercased()
        let name = (app.localizedName ?? "").lowercased()
        return bundle == "com.apple.music" || bundle == "com.spotify.client"
            || ["汽水音乐", "soda music", "qqmusic", "qq music", "网易云音乐", "netease", "cloudmusic", "酷狗音乐", "kugou", "酷我音乐", "kuwo"].contains { name.contains($0) }
    }
}

func activeMediaBundle() -> String? {
    let active = activeAudioPIDs()
    let apps = knownMusicApps()
    if let playing = apps.first(where: { appHasAudio($0, active: active) }), let bundle = playing.bundleIdentifier {
        return bundle
    }
    let pid = nowPlayingPID(timeout: 1.0)
    if pid > 0, let bundle = NSRunningApplication(processIdentifier: pid)?.bundleIdentifier {
        return bundle
    }
    return apps.first?.bundleIdentifier
}

/// MediaRemote 的“发送到指定 App”接口。必须带本地 origin 和现在播放 App 的
/// bundle identifier；直接 MRMediaRemoteSendCommand 在汽水音乐等 WebView 播放器上
/// 会返回 true 但被忽略。
func sendCommandToApp(_ command: UInt32, bundle explicitBundle: String?) -> Bool {
    guard let bundle = explicitBundle ?? activeMediaBundle(),
          let getOrigin = symbol("MRMediaRemoteGetLocalOrigin", as: GetLocalOrigin.self),
          let send = symbol("MRMediaRemoteSendCommandToApp", as: SendCommandToApp.self)
    else {
        return false
    }
    if explicitBundle != nil && NSRunningApplication.runningApplications(withBundleIdentifier: bundle).isEmpty {
        return false
    }
    let semaphore = DispatchSemaphore(value: 0)
    var handlerStatus: Int32 = -1
    let sent = send(command, nil, getOrigin(), bundle as CFString, 0, DispatchQueue.global(qos: .userInitiated)) { error, statuses in
        if error != 0 {
            handlerStatus = error
        } else if let values = statuses as? [NSNumber], let first = values.first {
            handlerStatus = first.int32Value
        } else {
            handlerStatus = 0
        }
        semaphore.signal()
    }
    guard sent else { return false }
    _ = semaphore.wait(timeout: .now() + 0.5)
    return handlerStatus == 0
}

func playerName() -> String {
    let pid = nowPlayingPID()
    guard pid > 0, let app = NSRunningApplication(processIdentifier: pid) else { return "系统媒体" }
    let name = app.localizedName ?? app.bundleIdentifier ?? "系统媒体"
    let lower = name.lowercased()
    if lower.contains("soda") || lower.contains("汽水") { return "汽水音乐" }
    if lower.contains("spotify") { return "Spotify" }
    if lower == "music" || lower.contains("apple music") { return "Apple Music" }
    if lower.contains("qq") { return "QQ音乐" }
    if lower.contains("netease") || lower.contains("cloudmusic") || lower.contains("网易") { return "网易云音乐" }
    if lower.contains("kugou") || lower.contains("酷狗") { return "酷狗音乐" }
    if lower.contains("kuwo") || lower.contains("酷我") { return "酷我音乐" }
    return name
}

func fnv1a(_ data: Data) -> String {
    var hash: UInt64 = 1469598103934665603
    for byte in data {
        hash ^= UInt64(byte)
        hash = hash &* 1099511628211
    }
    return String(hash, radix: 16)
}

func cacheArtwork(_ data: Data) -> String? {
    guard !data.isEmpty else { return nil }
    let first = [UInt8](data.prefix(12))
    let ext: String
    if first.starts(with: [0x89, 0x50, 0x4e, 0x47]) { ext = "png" }
    else if first.starts(with: [0xff, 0xd8, 0xff]) { ext = "jpg" }
    else if first.starts(with: [0x47, 0x49, 0x46]) { ext = "gif" }
    else if first.count >= 12 && String(bytes: first[8..<12], encoding: .ascii) == "WEBP" { ext = "webp" }
    else { return nil }

    let token = "\(fnv1a(data)).\(ext)"
    let root = ProcessInfo.processInfo.environment["JARVIS_MEDIA_CACHE"].map(URL.init(fileURLWithPath:)) ?? FileManager.default.temporaryDirectory
    try? FileManager.default.createDirectory(at: root, withIntermediateDirectories: true)
    let target = root.appendingPathComponent(token)
    if !FileManager.default.fileExists(atPath: target.path) {
        try? data.write(to: target, options: .atomic)
    }
    return token
}


struct AXReading {
    let title: String
    let artist: String
    let album: String
    let position: Double
    let duration: Double
}

func axAttribute(_ element: AXUIElement, _ name: String) -> AnyObject? {
    var value: CFTypeRef?
    let result = AXUIElementCopyAttributeValue(element, name as CFString, &value)
    return result == .success ? (value as AnyObject?) : nil
}

func axText(_ value: AnyObject?) -> String {
    guard let value else { return "" }
    if let text = value as? String { return text }
    if let number = value as? NSNumber { return number.stringValue }
    return ""
}

func axChildren(_ element: AXUIElement) -> [AXUIElement] {
    (axAttribute(element, kAXChildrenAttribute) as? [AXUIElement]) ?? []
}

func activeAudioPIDs() -> Set<pid_t> {
    var address = AudioObjectPropertyAddress(
        mSelector: kAudioHardwarePropertyProcessObjectList,
        mScope: kAudioObjectPropertyScopeGlobal,
        mElement: kAudioObjectPropertyElementMain
    )
    let system = AudioObjectID(kAudioObjectSystemObject)
    var size: UInt32 = 0
    guard AudioObjectGetPropertyDataSize(system, &address, 0, nil, &size) == noErr else { return [] }
    let count = Int(size) / MemoryLayout<AudioObjectID>.size
    var objects = [AudioObjectID](repeating: 0, count: count)
    guard AudioObjectGetPropertyData(system, &address, 0, nil, &size, &objects) == noErr else { return [] }
    var output = Set<pid_t>()
    for object in objects {
        var pid: pid_t = 0
        var pidSize = UInt32(MemoryLayout<pid_t>.size)
        var pidAddress = AudioObjectPropertyAddress(
            mSelector: kAudioProcessPropertyPID,
            mScope: kAudioObjectPropertyScopeGlobal,
            mElement: kAudioObjectPropertyElementMain
        )
        guard AudioObjectGetPropertyData(object, &pidAddress, 0, nil, &pidSize, &pid) == noErr else { continue }
        var running: UInt32 = 0
        var runningSize = UInt32(MemoryLayout<UInt32>.size)
        var runningAddress = AudioObjectPropertyAddress(
            mSelector: kAudioProcessPropertyIsRunningOutput,
            mScope: kAudioObjectPropertyScopeGlobal,
            mElement: kAudioObjectPropertyElementMain
        )
        if AudioObjectGetPropertyData(object, &runningAddress, 0, nil, &runningSize, &running) == noErr,
           running != 0 {
            output.insert(pid)
        }
    }
    return output
}

func childPIDs(_ parent: pid_t) -> [pid_t] {
    var children = [pid_t](repeating: 0, count: 128)
    let bytes = proc_listchildpids(parent, &children, Int32(MemoryLayout<pid_t>.size * children.count))
    guard bytes > 0 else { return [] }
    return Array(children.prefix(Int(bytes) / MemoryLayout<pid_t>.size))
}

func appHasAudio(_ app: NSRunningApplication, active: Set<pid_t>) -> Bool {
    if active.contains(app.processIdentifier) { return true }
    var queue = childPIDs(app.processIdentifier)
    var seen = Set<pid_t>()
    while let pid = queue.popLast() {
        if !seen.insert(pid).inserted { continue }
        if active.contains(pid) { return true }
        if seen.count < 256 { queue.append(contentsOf: childPIDs(pid)) }
    }
    return false
}

func runningFallbackApp() -> (NSRunningApplication, String)? {
    let definitions: [(String, [String])] = [
        ("汽水音乐", ["汽水音乐", "soda music"]),
        ("QQ音乐", ["QQ音乐", "qqmusic", "qq music"]),
        ("网易云音乐", ["网易云音乐", "netease", "cloudmusic"]),
        ("酷狗音乐", ["酷狗音乐", "kugou"]),
        ("酷我音乐", ["酷我音乐", "kuwo"]),
    ]
    for (name, aliases) in definitions {
        if let app = NSWorkspace.shared.runningApplications.first(where: { app in
            guard app.activationPolicy == .regular else { return false }
            let candidates = [app.localizedName ?? "", app.bundleIdentifier ?? ""].map { $0.lowercased() }
            return aliases.contains { alias in candidates.contains { $0.contains(alias.lowercased()) } }
        }) {
            return (app, name)
        }
    }
    return nil
}

func axReading(_ app: NSRunningApplication) -> AXReading? {
    // Never request TCC from this short-lived helper. The helper restarts for
    // every media poll; asking here causes macOS to show the Accessibility
    // prompt repeatedly. The host application owns the one-time guidance.
    guard AXIsProcessTrusted() else { return nil }
    let root = AXUIElementCreateApplication(app.processIdentifier)
    guard let windows = axAttribute(root, kAXWindowsAttribute) as? [AXUIElement], !windows.isEmpty else { return nil }
    let window = windows.first(where: { axText(axAttribute($0, kAXSubroleAttribute)) == "AXStandardWindow" }) ?? windows[0]
    struct Node { let role: String; let value: String; let description: String }
    var nodes: [Node] = []
    var stack: [(AXUIElement, Int)] = [(window, 0)]
    while let (element, depth) = stack.popLast(), nodes.count < 2400, depth < 32 {
        nodes.append(Node(
            role: axText(axAttribute(element, kAXRoleAttribute)),
            value: axText(axAttribute(element, kAXValueAttribute)),
            description: axText(axAttribute(element, kAXDescriptionAttribute))
        ))
        let children = axChildren(element)
        for child in children.reversed() { stack.append((child, depth + 1)) }
    }

    let fixed = Set(["推荐", "听歌模式", "我的音乐", "我喜欢的音乐", "抖音收藏的音乐", "历史播放", "创建的歌单", "关注", "VIP", "全景声"])
    let timePattern = try! NSRegularExpression(pattern: #"^\s*\d{1,2}:\d{2}\s*(/|$)"#)
    func isTime(_ value: String) -> Bool {
        timePattern.firstMatch(in: value, range: NSRange(value.startIndex..<value.endIndex, in: value)) != nil
    }
    func isMetadata(_ value: String) -> Bool {
        let text = value.trimmingCharacters(in: .whitespacesAndNewlines)
        return !text.isEmpty && !fixed.contains(text) && !isTime(text)
            && text.count <= 120 && text.range(of: #"^\d+[wW万+]*$"#, options: .regularExpression) == nil
    }
    let artwork = nodes.firstIndex(where: {
        $0.role == "AXImage" && ($0.description.contains(".jpg") || $0.description.contains(".png") || $0.description.contains(".webp"))
    })
    guard let artwork,
          let titleIndex = nodes[(artwork + 1)...].firstIndex(where: {
              $0.role == "AXStaticText" && isMetadata($0.value)
          })
    else { return nil }
    let title = nodes[titleIndex].value.trimmingCharacters(in: .whitespacesAndNewlines)
    guard !title.isEmpty else { return nil }

    var artist = ""
    if let linkIndex = nodes[(titleIndex + 1)...].firstIndex(where: { $0.role == "AXLink" }) {
        artist = nodes[linkIndex].description
        if artist.isEmpty {
            artist = nodes[(linkIndex + 1)...].first(where: {
                $0.role == "AXStaticText" && isMetadata($0.value)
            })?.value ?? ""
        }
    }

    let pattern = try! NSRegularExpression(pattern: #"^\s*(\d{1,2}):(\d{2})\s*/\s*(\d{1,2}):(\d{2})\s*$"#)
    var position = 0.0
    var duration = 0.0
    for node in nodes where node.role == "AXStaticText" {
        let range = NSRange(node.value.startIndex..<node.value.endIndex, in: node.value)
        if let match = pattern.firstMatch(in: node.value, range: range),
           let m1 = Range(match.range(at: 1), in: node.value),
           let m2 = Range(match.range(at: 2), in: node.value),
           let m3 = Range(match.range(at: 3), in: node.value),
           let m4 = Range(match.range(at: 4), in: node.value) {
            position = (Double(node.value[m1]) ?? 0) * 60 + (Double(node.value[m2]) ?? 0)
            duration = (Double(node.value[m3]) ?? 0) * 60 + (Double(node.value[m4]) ?? 0)
        }
    }
    return AXReading(title: title, artist: artist, album: "", position: position, duration: duration)
}

func runAppleScript(_ body: String) -> String? {
    let process = Process()
    process.executableURL = URL(fileURLWithPath: "/usr/bin/osascript")
    process.arguments = ["-e", body]
    let pipe = Pipe()
    process.standardOutput = pipe
    process.standardError = FileHandle.nullDevice
    do {
        try process.run()
        process.waitUntilExit()
        guard process.terminationStatus == 0 else { return nil }
        let data = pipe.fileHandleForReading.readDataToEndOfFile()
        return String(data: data, encoding: .utf8)?.trimmingCharacters(in: .whitespacesAndNewlines)
    } catch { return nil }
}

func appRunning(name: String, bundle: String) -> Bool {
    !NSRunningApplication.runningApplications(withBundleIdentifier: bundle).isEmpty
        || NSWorkspace.shared.runningApplications.contains(where: {
            $0.activationPolicy == .regular && $0.localizedName == name
        })
}

func scriptedSnapshot() -> [String: Any]? {
    let music = """
    tell application "System Events" to set running to exists process "Music"
    if not running then return ""
    try
      tell application "Music"
        if player state is stopped then return ""
        set sep to ASCII character 31
        return "active" & sep & (player state as text) & sep & (name of current track) & sep & (artist of current track) & sep & (album of current track) & sep & (player position as text) & sep & (duration of current track as text)
      end tell
    end try
    return ""
    """
    let spotify = """
    tell application "System Events" to set running to exists process "Spotify"
    if not running then return ""
    try
      tell application "Spotify"
        if player state is stopped then return ""
        set sep to ASCII character 31
        return "active" & sep & (player state as text) & sep & (name of current track) & sep & (artist of current track) & sep & (album of current track) & sep & (player position as text) & sep & ((duration of current track) / 1000 as text)
      end tell
    end try
    return ""
    """
    for (cue, name, bundle, script) in [
        ("Music", "Apple Music", "com.apple.Music", music),
        ("Spotify", "Spotify", "com.spotify.client", spotify),
    ] {
        guard appRunning(name: cue, bundle: bundle) else { continue }
        guard let text = runAppleScript(script), !text.isEmpty else { continue }
        let fields = text.components(separatedBy: "\u{1f}")
        guard fields.count >= 7 else { continue }
        return [
            "active": true, "source": name, "title": fields[2], "artist": fields[3], "album": fields[4],
            "playing": fields[1].lowercased() == "playing", "position": Double(fields[5]) ?? 0,
            "duration": Double(fields[6]) ?? 0, "artwork_token": "", "audio_active": true, "fallback": false
        ]
    }
    return nil
}

func sendMediaKey(_ key: Int32) {
    for (flags, state) in [(NSEvent.ModifierFlags(rawValue: 0xa00), Int32(0xa)), (NSEvent.ModifierFlags(rawValue: 0xb00), Int32(0xb))] {
        if let event = NSEvent.otherEvent(with: .systemDefined, location: .zero, modifierFlags: flags, timestamp: 0,
                                          windowNumber: 0, context: nil, subtype: 8,
                                          data1: Int((key << 16) | (state << 8)), data2: -1),
           let cg = event.cgEvent {
            cg.post(tap: .cghidEventTap)
        }
    }
}

func emitSnapshot() {
    if let scripted = scriptedSnapshot() {
        emit(scripted)
        return
    }
    let activeAudio = activeAudioPIDs()
    if let (app, name) = runningFallbackApp() {
        guard AXIsProcessTrusted() else {
            let audioActive = appHasAudio(app, active: activeAudio)
            emit(["active": false, "playing": false, "source": name,
                  "audio_active": audioActive, "fallback": true, "permission_denied": true])
            return
        }
        if let reading = axReading(app) {
            let audioActive = appHasAudio(app, active: activeAudio)
            emit([
                "active": true, "source": name, "title": reading.title, "artist": reading.artist,
                "album": reading.album, "playing": false, "position": reading.position,
                "duration": reading.duration, "artwork_token": "", "audio_active": audioActive,
                "fallback": true, "permission_denied": false
            ])
            return
        }
    }
    let info = nowPlayingInfo()
    guard !info.isEmpty else {
        emit(["active": false, "playing": false, "source": playerName()])
        return
    }
    let playbackRate = (info["kMRMediaRemoteNowPlayingInfoPlaybackRate"] as? NSNumber)?.doubleValue
    let mediaPlaying = playbackRate.map { $0 > 0.5 }
    let title = info["kMRMediaRemoteNowPlayingInfoTitle"] as? String ?? ""
    let artist = info["kMRMediaRemoteNowPlayingInfoArtist"] as? String ?? ""
    let album = info["kMRMediaRemoteNowPlayingInfoAlbum"] as? String ?? ""
    let duration = max(0, info["kMRMediaRemoteNowPlayingInfoDuration"] as? Double ?? 0)
    let elapsed = max(0, info["kMRMediaRemoteNowPlayingInfoElapsedTime"] as? Double ?? 0)
    let rate = playbackRate ?? (mediaPlaying == true ? 1 : 0)
    let playing = mediaPlaying ?? (rate > 0.5)
    var position = elapsed
    if playing, let timestamp = info["kMRMediaRemoteNowPlayingInfoTimestamp"] as? Date {
        position += Date().timeIntervalSince(timestamp) * rate
    }
    if duration > 0 { position = min(duration, max(0, position)) }
    let artworkData = info["kMRMediaRemoteNowPlayingInfoArtworkData"] as? Data
    let artworkToken = artworkData.flatMap(cacheArtwork) ?? ""

    emit([
        "active": !title.isEmpty || !artist.isEmpty,
        "source": playerName(),
        "title": title,
        "artist": artist,
        "album": album,
        "playing": playing,
        "position": position,
        "duration": duration,
        "artwork_token": artworkToken,
        "audio_active": playing,
        "fallback": false
    ])
}

func emit(_ value: [String: Any]) {
    guard let data = try? JSONSerialization.data(withJSONObject: value),
          let text = String(data: data, encoding: .utf8) else {
        fputs("{}\n", stdout)
        return
    }
    print(text)
}

let action = CommandLine.arguments.count > 1 ? CommandLine.arguments[1] : "snapshot"
let explicitBundle: String? = {
    guard let index = CommandLine.arguments.firstIndex(of: "--bundle"),
          CommandLine.arguments.indices.contains(index + 1) else { return nil }
    return CommandLine.arguments[index + 1]
}()
switch action {
case "snapshot":
    emitSnapshot()
case "play", "pause", "toggle", "next", "previous":
    let command: UInt32
    switch action {
    case "play": command = 0
    case "pause": command = 1
    case "toggle": command = 2
    case "next": command = 4
    default: command = 5
    }
    if sendCommandToApp(command, bundle: explicitBundle) {
        emit(["ok": true])
        break
    }
    // 指定了音乐 App 时绝不回退到“当前系统媒体”，否则可能控制到浏览器/视频。
    if explicitBundle != nil { exit(6) }
    // 极少数没有 bundle 或未注册 App 的播放器，最后才回退到系统媒体键。
    let key: Int32
    switch action {
    case "next": key = 17
    case "previous": key = 18
    default: key = 16
    }
    if runningFallbackApp() != nil {
        sendMediaKey(key)
        emit(["ok": true])
        break
    }
    guard let send = symbol("MRMediaRemoteSendCommand", as: SendCommand.self) else { exit(3) }
    let sent = send(command, nil)
    if !sent { exit(6) }
    emit(["ok": true])
case "seek":
    guard CommandLine.arguments.count > 2,
          let seconds = Double(CommandLine.arguments[2]),
          let setElapsed = symbol("MRMediaRemoteSetElapsedTime", as: SetElapsedTime.self) else { exit(4) }
    setElapsed(max(0, seconds))
    emit(["ok": true])
default:
    fputs("unknown action\n", stderr)
    exit(5)
}
