import SwiftUI
import AppKit
import UniformTypeIdentifiers

enum DeckFunction: String, CaseIterable, Identifiable {
    case merge = "Merge", pdf = "PDF to PowerPoint", resize = "Resize slides", notes = "Extract notes", images = "Images to PowerPoint", media = "Extract media"
    var id: String { rawValue }
}

struct MainView: View {
    @AppStorage("slideSize") private var sizeChoice = SlideSizeChoice.automatic.rawValue
    @AppStorage("customWidth") private var customWidth = 1920
    @AppStorage("customHeight") private var customHeight = 1080
    @AppStorage("imageLayout") private var imageLayout = ImageLayout.one.rawValue
    @AppStorage("imageShuffle") private var imageShuffle = false
    @AppStorage("imageTransition") private var imageTransition = SlideTransition.fade.rawValue
    @AppStorage("imageAdvance") private var imageAdvance = 0   // seconds; 0 = on click
    @AppStorage("imageBackground") private var imageBackground = "000000"   // RRGGBB, for several per slide
    /// The background colour as a SwiftUI colour, stored as RRGGBB.
    private var backgroundColour: Binding<Color> {
        Binding(get: {
            let v = Int(imageBackground, radix: 16) ?? 0
            return Color(.sRGB, red: Double((v >> 16) & 255) / 255, green: Double((v >> 8) & 255) / 255, blue: Double(v & 255) / 255)
        }, set: { colour in
            guard let c = NSColor(colour).usingColorSpace(.sRGB) else { return }
            imageBackground = String(format: "%02X%02X%02X", Int((c.redComponent * 255).rounded()), Int((c.greenComponent * 255).rounded()), Int((c.blueComponent * 255).rounded()))
        })
    }
    @AppStorage("mediaImages") private var mediaImages = true
    @AppStorage("mediaAudio") private var mediaAudio = true
    @AppStorage("mediaVideo") private var mediaVideo = true
    @State private var someSlides = false
    @State private var slidesText = ""
    @State private var function = DeckFunction.merge
    @State private var dropTarget = false
    @AppStorage("checkUpdates") private var checkUpdates = true
    @AppStorage("skippedVersion") private var skippedVersion = ""
    @State private var pendingUpdate: Updater.Release?
    @State private var showUpdate = false
    @State private var updateTimer: Timer?
    @State private var images: [URL] = []
    @State private var advanceText = "5"
    @State private var files: [URL] = []
    @State private var selected: URL?
    @State private var source: URL?
    @State private var busy = false
    @State private var status = "Add the presentations in the order you want to merge them."
    @State private var mergeResult: URL?
    @State private var validation: [FileValidation] = []
    @State private var toolReport: ToolReport?
    @State private var showChecks = false
    @State private var showSettings = false

    private var isAutomatic: Bool { (SlideSizeChoice(rawValue: sizeChoice) ?? .automatic) == .automatic }
    private var sizeSummary: String {
        let choice = SlideSizeChoice(rawValue: sizeChoice) ?? .automatic
        if choice == .automatic { return "Automatic (the size every presentation shares; otherwise 16:9)" }
        let (w, h) = choice.pixels ?? (customWidth, customHeight)
        return "\(w) × \(h) px" + (choice == .custom ? " (custom)" : "")
    }
    private var explanation: String {
        switch function {
        case .merge:
            return "Combines the presentations in the order shown. Each one keeps its masters, themes, animations, transitions, media and embedded fonts, and is adapted to the slide size first. Slide size: \(sizeSummary)."
        case .pdf:
            return isAutomatic
                ? "One slide per PDF page, as an image, using the first page's proportion; text is not editable. Slide size: Automatic."
                : "One slide per PDF page, as an image fitted to \(sizeSummary); text is not editable."
        case .resize:
            return isAutomatic
                ? "Widens the slides to 16:9 without changing the design: the content is scaled as a whole and centred, and only the background extends into the new margins. Choose another size in Settings."
                : "Adapts the slides to \(sizeSummary): the design does not change: the content is scaled as a whole and centred, and only the background extends into the new margins (photos with their own colours, videos with a blurred copy)."
        case .notes:
            return "One black 16:9 slide per original slide, with its speaker notes as editable white text. Slides without notes show “No Notes on this slide”."
        case .media:
            return "Copies the pictures, sounds and videos placed on the chosen slides into a new folder, byte for byte. Pictures from layouts and masters (logos, template backgrounds) are not included."
        case .images:
            return "One slide per picture, or several per slide. Pictures are never cropped or stretched; JPEG, PNG and GIF go in unchanged. Slide size: \(isAutomatic ? "16:9 (1280 × 720 px)" : sizeSummary)."
        }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            HStack(alignment: .firstTextBaseline) {
                Text("PPT Show Tools").font(.largeTitle.bold())
                Spacer()
                Button("Settings…") { showSettings = true }
            }
            // A pop-up menu: the list of functions keeps growing.
            Picker("Function", selection: $function) {
                ForEach(DeckFunction.allCases) { Text($0.rawValue).tag($0) }
            }.pickerStyle(.menu).fixedSize()
            Text(explanation).font(.callout).foregroundStyle(.secondary)
            if function == .merge { mergeContent } else if function == .images { imageContent } else { fileContent }
            if busy { ProgressView(function == .merge ? "Merging…" : "Converting and checking…") }
            Text(status).font(.callout).textSelection(.enabled)
            resultButtons
            if let toolReport, function != .merge, function != .images { reportDetails(toolReport) }
            if function != .merge && function != .images { Spacer(minLength: 0) }
        }
        .padding(24).frame(minWidth: 680, maxWidth: .infinity, minHeight: 520, maxHeight: .infinity, alignment: .topLeading)
        // Files can be dropped anywhere on the window, on every function.
        .contentShape(Rectangle())
        .onDrop(of: [UTType.fileURL], isTargeted: $dropTarget, perform: dropped)
        .overlay { if dropTarget { RoundedRectangle(cornerRadius: 10).stroke(Color.accentColor, lineWidth: 3).padding(6).allowsHitTesting(false) } }
        .disabled(busy)
        .onChange(of: function) {
            source = nil; toolReport = nil; selected = nil
            status = function == .merge ? "Add the presentations in the order you want to merge them." : function == .images ? "Add pictures or folders; they go in the order shown." : "Choose the original file."
        }
        .background(WindowFitter())
        .sheet(isPresented: $showChecks) { ChecksSheet(validation: validation) { showChecks = false } }
        .sheet(isPresented: $showSettings) { SettingsSheet(close: { showSettings = false }, checkNow: { showSettings = false; checkForUpdates(manual: true) }) }
        .sheet(isPresented: $showUpdate) {
            if let pendingUpdate {
                UpdateSheet(release: pendingUpdate, install: { showUpdate = false; installUpdate(pendingUpdate) },
                            later: { showUpdate = false }, skip: { skippedVersion = pendingUpdate.versionText; showUpdate = false })
            }
        }
        .onAppear {
            // First check a few seconds after start-up, then every 12 hours.
            DispatchQueue.main.asyncAfter(deadline: .now() + 5) { checkForUpdates(manual: false) }
            updateTimer = Timer.scheduledTimer(withTimeInterval: Updater.checkInterval, repeats: true) { _ in Task { @MainActor in checkForUpdates(manual: false) } }
        }
    }

    // MARK: Updates

    /// Automatic checks are silent when nothing is new or GitHub cannot be reached.
    private func checkForUpdates(manual: Bool) {
        guard manual || (checkUpdates && !busy && !showUpdate) else { return }
        if manual { status = "Checking for updates…" }
        DispatchQueue.global(qos: .utility).async {
            do {
                let release = try Updater.latest()
                DispatchQueue.main.async {
                    guard let release else { if manual { status = "PPT Show Tools \(Updater.currentVersion) is the latest version." }; return }
                    if manual || release.versionText != skippedVersion {
                        pendingUpdate = release; showUpdate = true
                        if manual { status = "PPT Show Tools \(release.versionText) is available." }
                    }
                }
            } catch {
                if manual { DispatchQueue.main.async { status = "Could not check for updates: " + error.localizedDescription } }
            }
        }
    }

    private func installUpdate(_ release: Updater.Release) {
        busy = true; status = "Preparing the update…"
        let app = Bundle.main.bundleURL
        DispatchQueue.global(qos: .userInitiated).async {
            do {
                let dmg = try Updater.download(release) { message in DispatchQueue.main.async { status = message } }
                DispatchQueue.main.async { status = "Installing PPT Show Tools \(release.versionText)…" }
                try Updater.install(dmg: dmg, over: app, expectedVersion: release.versionText)
                try? FileManager.default.removeItem(at: dmg.deletingLastPathComponent())
                DispatchQueue.main.async {
                    // Open the new version, then quit this one.
                    let configuration = NSWorkspace.OpenConfiguration(); configuration.createsNewApplicationInstance = true
                    NSWorkspace.shared.openApplication(at: app, configuration: configuration) { _, _ in DispatchQueue.main.async { NSApp.terminate(nil) } }
                }
            } catch {
                DispatchQueue.main.async {
                    busy = false
                    status = "The update was not installed: " + error.localizedDescription + " You can download it from GitHub."
                    NSWorkspace.shared.open(release.page)
                }
            }
        }
    }

    // MARK: Dropped files

    /// Keeps the dropped order even if file delivery is asynchronous.
    private func dropped(_ providers: [NSItemProvider]) -> Bool {
        Task { @MainActor in
            var urls: [URL] = []
            for provider in providers {
                let data: Data? = await withCheckedContinuation { continuation in
                    _ = provider.loadDataRepresentation(forTypeIdentifier: UTType.fileURL.identifier) { d, _ in continuation.resume(returning: d) }
                }
                if let data, let url = URL(dataRepresentation: data, relativeTo: nil) { urls.append(url) }
            }
            receive(urls)
        }
        return true
    }

    /// Dropped files go where the current function needs them.
    private func receive(_ urls: [URL]) {
        guard !busy, !urls.isEmpty else { return }
        switch function {
        case .merge:
            let before = files.count
            add(urls)
            if files.count == before {
                let presentations = urls.contains { ["pptx", "pptm"].contains($0.pathExtension.lowercased()) }
                status = presentations ? "Already in the list." : "Only PowerPoint files (PPTX or PPTM) can be merged."
            }
        case .images:
            addImages(urls)
        default:
            let wanted = function == .pdf ? ["pdf"] : ["pptx", "pptm"]
            if let url = urls.first(where: { wanted.contains($0.pathExtension.lowercased()) }) {
                source = url; toolReport = nil
                status = function == .media ? "Ready to extract." : "Ready to create a new copy."
            } else {
                status = function == .pdf ? "Drop a PDF file here." : "Drop a PowerPoint file (PPTX or PPTM) here."
            }
        }
    }

    // MARK: Merge

    private var mergeContent: some View {
        VStack(alignment: .leading, spacing: 16) {
            List(selection: $selected) {
                ForEach(Array(files.enumerated()), id: \.element) { i, file in
                    Text("\(i + 1). \(file.lastPathComponent)").tag(file)
                }
            }.onDrop(of: [UTType.fileURL], isTargeted: $dropTarget, perform: dropped)
            HStack {
                Button("Add…") {
                    let panel = NSOpenPanel(); panel.allowsMultipleSelection = true; panel.allowedContentTypes = presentationTypes
                    if panel.runModal() == .OK { add(panel.urls) }
                }
                Button("Up") { move(-1) }.disabled(selected == nil)
                Button("Down") { move(1) }.disabled(selected == nil)
                Button("Remove") { files.removeAll { $0 == selected }; selected = nil }.disabled(selected == nil)
                Spacer()
                Button("Merge and save with PowerPoint…") { merge(powerPoint: true) }.disabled(files.count < 2)
                    .help("Merges the presentations and has Microsoft PowerPoint open and save the result. Your keyboard and mouse are not used.")
                Button("Merge…") { merge(powerPoint: false) }.disabled(files.count < 2).keyboardShortcut(.defaultAction)
            }
        }
    }

    private var presentationTypes: [UTType] { [UTType(filenameExtension: "pptx")!, UTType(filenameExtension: "pptm")!] }
    private func add(_ urls: [URL]) { for url in urls where ["pptx", "pptm"].contains(url.pathExtension.lowercased()) && !files.contains(url) { files.append(url) } }
    private func move(_ delta: Int) {
        guard let selected, let i = files.firstIndex(of: selected), files.indices.contains(i + delta) else { return }
        files.swapAt(i, i + delta)
    }

    private func merge(powerPoint: Bool) {
        let fixed: (Int64, Int64)?
        do { fixed = try SlideSizeChoice.fixedSize(choice: sizeChoice, width: customWidth, height: customHeight) } catch { status = error.localizedDescription; return }
        let isMacro = !powerPoint && files.first?.pathExtension.lowercased() == "pptm"
        let panel = NSSavePanel()
        panel.directoryURL = files.first?.deletingLastPathComponent()
        panel.nameFieldStringValue = "Merged presentation.\(isMacro ? "pptm" : "pptx")"
        panel.allowedContentTypes = powerPoint ? [UTType(filenameExtension: "pptx")!] : isMacro ? presentationTypes.reversed() : presentationTypes
        guard panel.runModal() == .OK, let output = panel.url else { return }
        runMerge(inputs: files, output: output, fixed: fixed, powerPoint: powerPoint)
    }

    private func runMerge(inputs: [URL], output: URL, fixed: (Int64, Int64)?, powerPoint: Bool) {
        busy = true; mergeResult = nil; validation = []
        DispatchQueue.global(qos: .userInitiated).async {
            do {
                let passed: Bool, slides: Int, checks: [FileValidation]
                if powerPoint {
                    guard NSWorkspace.shared.urlForApplication(withBundleIdentifier: PowerPointSave.bundleID) != nil else { try fail("Microsoft PowerPoint was not found.") }
                    let report = try PowerPointSave.merge(inputs: inputs, output: output, fixedSize: fixed) { message in DispatchQueue.main.async { status = message } }
                    (passed, slides, checks) = (report.passed, report.powerPointSlides, report.validation)
                } else {
                    let report = try OpenXMLMerger().merge(inputs: inputs, output: output, fixedSize: fixed)
                    (passed, slides, checks) = (report.structuralValidationPassed, report.totalSlides, report.validation)
                }
                DispatchQueue.main.async {
                    // No window opens by itself: the details are behind “Checks per file”.
                    mergeResult = output; validation = checks; busy = false
                    status = passed
                        ? "\(slides) slides\(powerPoint ? " saved by PowerPoint" : ""). Structural checks passed; visual and playback review pending."
                        : "Import NOT correct: differences found. Open “Checks per file” before using the output."
                }
            } catch {
                DispatchQueue.main.async { status = error.localizedDescription; busy = false }
            }
        }
    }

    // MARK: Images

    private var imageContent: some View {
        VStack(alignment: .leading, spacing: 16) {
            List(selection: $selected) {
                ForEach(Array(images.enumerated()), id: \.element) { i, file in
                    Text("\(i + 1). \(file.lastPathComponent)").tag(file)
                }
            }.onDrop(of: [UTType.fileURL], isTargeted: $dropTarget, perform: dropped)
            HStack(spacing: 16) {
                Picker("Layout", selection: $imageLayout) {
                    ForEach(ImageLayout.allCases) { Text($0.title).tag($0.rawValue) }
                }.pickerStyle(.segmented).fixedSize()
                Picker("Transition", selection: $imageTransition) {
                    ForEach(SlideTransition.allCases) { Text($0.title).tag($0.rawValue) }
                }.pickerStyle(.menu).fixedSize()
                // With several pictures per slide the background shows: the user picks it.
                if imageLayout != ImageLayout.one.rawValue {
                    ColorPicker("Background", selection: backgroundColour, supportsOpacity: false).fixedSize()
                }
            }
            HStack(spacing: 8) {
                Picker("Advance", selection: Binding(get: { imageAdvance > 0 }, set: { imageAdvance = $0 ? max(1, Int(advanceText) ?? 5) : 0 })) {
                    Text("On click").tag(false)
                    Text("Every").tag(true)
                }.pickerStyle(.radioGroup).horizontalRadioGroupLayout().fixedSize()
                TextField("", text: $advanceText).frame(width: 44).multilineTextAlignment(.trailing)
                    .onChange(of: advanceText) {
                        let digits = advanceText.filter(\.isNumber)
                        if digits != advanceText { advanceText = digits }
                        if let n = Int(digits), n > 0, n <= 3600 { imageAdvance = n }
                    }
                Text("s")
                Toggle("Random order", isOn: $imageShuffle).padding(.leading, 16)
            }
            HStack {
                Button("Add images…") {
                    let panel = NSOpenPanel(); panel.allowsMultipleSelection = true
                    panel.allowedContentTypes = PresentationTools.imageExtensions.compactMap { UTType(filenameExtension: $0) }
                    if panel.runModal() == .OK { addImages(panel.urls) }
                }
                Button("Add folder…") {
                    let panel = NSOpenPanel(); panel.canChooseDirectories = true; panel.canChooseFiles = false; panel.allowsMultipleSelection = true
                    if panel.runModal() == .OK { addImages(panel.urls) }
                }
                Button("Up") { moveImage(-1) }.disabled(selected == nil)
                Button("Down") { moveImage(1) }.disabled(selected == nil)
                Button("Remove") { images.removeAll { $0 == selected }; selected = nil }.disabled(selected == nil)
                Spacer()
                Button("Create presentation…", action: createFromImages).disabled(images.isEmpty).keyboardShortcut(.defaultAction)
            }
        }
        .onAppear { if imageAdvance > 0 { advanceText = String(imageAdvance) } }
    }

    /// Folders are expanded into their pictures right away, so the list shows the real order.
    private func addImages(_ urls: [URL]) {
        for url in PresentationTools.imageFiles(in: urls) where !images.contains(url) { images.append(url) }
        status = images.isEmpty ? "No pictures found there." : "\(images.count) pictures, in the order shown."
    }
    private func moveImage(_ delta: Int) {
        guard let selected, let i = images.firstIndex(of: selected), images.indices.contains(i + delta) else { return }
        images.swapAt(i, i + delta)
    }

    private func createFromImages() {
        let fixed: (Int64, Int64)?
        do { fixed = try SlideSizeChoice.fixedSize(choice: sizeChoice, width: customWidth, height: customHeight) } catch { status = error.localizedDescription; return }
        let inputs = images, layout = ImageLayout(rawValue: imageLayout) ?? .one, transition = SlideTransition(rawValue: imageTransition) ?? .none
        let advance = imageAdvance > 0 ? Double(imageAdvance) : nil, background = imageBackground, shuffle = imageShuffle
        let panel = NSSavePanel()
        let folder = inputs.first?.deletingLastPathComponent()
        panel.directoryURL = folder
        panel.nameFieldStringValue = (folder?.lastPathComponent ?? "Pictures") + ".pptx"
        panel.allowedContentTypes = [UTType(filenameExtension: "pptx")!]
        guard panel.runModal() == .OK, let output = panel.url else { return }
        busy = true; toolReport = nil; mergeResult = nil; status = "Creating and checking…"
        DispatchQueue.global(qos: .userInitiated).async {
            do {
                let report = try PresentationTools.imagesToPPT(inputs: inputs, output: output, fixedSize: fixed, layout: layout, transition: transition, advance: advance, background: background, shuffle: shuffle)
                let pictures = report.checks.first ?? ""
                DispatchQueue.main.async { toolReport = report; busy = false; status = pictures + ". Checks passed; review the appearance in PowerPoint." }
            } catch {
                let log = PresentationTools.logFailure(output: output, error: error)
                DispatchQueue.main.async { busy = false; status = "STOPPED: " + error.localizedDescription + "\nLog: " + log }
            }
        }
    }

    // MARK: Single-file functions

    private var actionTitle: String {
        switch function {
        case .pdf: return "Convert to PowerPoint…"
        case .resize: return "Resize…"
        case .notes: return "Extract notes…"
        case .merge: return "Merge…"
        case .images: return "Create presentation…"
        case .media: return "Extract media…"
        }
    }

    private var fileContent: some View {
        VStack(alignment: .leading, spacing: 16) {
            HStack {
                Button("Choose file…", action: choose)
                Text(source?.lastPathComponent ?? "No file selected").lineLimit(2).textSelection(.enabled)
            }
            if function == .media { mediaOptions }
            Text(function == .media ? "The files are copied into a new folder; the presentation is not changed." : "A new file is created; the original is not changed. The checks run automatically.").font(.callout).foregroundStyle(.secondary)
            Button(actionTitle, action: startTool).disabled(source == nil || (function == .media && !mediaImages && !mediaAudio && !mediaVideo)).keyboardShortcut(.defaultAction)
        }
    }

    private var mediaOptions: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack(spacing: 16) {
                Text("Extract")
                Toggle("Images", isOn: $mediaImages)
                Toggle("Audio", isOn: $mediaAudio)
                Toggle("Video", isOn: $mediaVideo)
            }.toggleStyle(.checkbox)
            HStack(spacing: 8) {
                Picker("From", selection: $someSlides) {
                    Text("All slides").tag(false)
                    Text("Slides:").tag(true)
                }.pickerStyle(.radioGroup).horizontalRadioGroupLayout().fixedSize()
                TextField("1-3, 5, 8", text: $slidesText).frame(width: 140)
                    .onChange(of: slidesText) { if !slidesText.isEmpty { someSlides = true } }
            }
        }
    }

    private func choose() {
        let panel = NSOpenPanel(); panel.allowedContentTypes = function == .pdf ? [.pdf] : presentationTypes
        if panel.runModal() == .OK { source = panel.url; toolReport = nil; status = "Ready to create a new copy." }
    }

    private func extractMedia(_ source: URL) {
        var kinds = Set<MediaKind>()
        if mediaImages { kinds.insert(.images) }
        if mediaAudio { kinds.insert(.audio) }
        if mediaVideo { kinds.insert(.video) }
        let slides = someSlides ? slidesText : "all"
        let panel = NSOpenPanel()
        panel.canChooseDirectories = true; panel.canChooseFiles = false; panel.canCreateDirectories = true
        panel.directoryURL = source.deletingLastPathComponent()
        panel.prompt = "Extract Here"
        panel.message = "A new folder, “\(source.deletingPathExtension().lastPathComponent) media”, is created inside the folder you choose."
        guard panel.runModal() == .OK, let destination = panel.url else { return }
        busy = true; toolReport = nil; mergeResult = nil; status = "Extracting and checking…"
        DispatchQueue.global(qos: .userInitiated).async {
            do {
                let report = try PresentationTools.extractMedia(input: source, destination: destination, kinds: kinds, slides: slides)
                let summary = report.checks.first ?? ""
                DispatchQueue.main.async { toolReport = report; busy = false; status = summary + ", copied into “\(URL(fileURLWithPath: report.output).lastPathComponent)”." }
            } catch {
                let log = PresentationTools.logFailure(output: destination.appendingPathComponent("media"), error: error)
                DispatchQueue.main.async { busy = false; status = "STOPPED: " + error.localizedDescription + "\nLog: " + log }
            }
        }
    }

    private func startTool() {
        guard let source else { return }
        if function == .media { extractMedia(source); return }
        let fixed: (Int64, Int64)?
        do { fixed = try SlideSizeChoice.fixedSize(choice: sizeChoice, width: customWidth, height: customHeight) } catch { status = error.localizedDescription; return }
        let task = function
        let ext = task == .resize ? source.pathExtension.lowercased() : "pptx"
        let suffix = task == .notes ? " notes" : task == .resize ? " resized" : ""
        let panel = NSSavePanel()
        panel.directoryURL = source.deletingLastPathComponent()
        panel.nameFieldStringValue = source.deletingPathExtension().lastPathComponent + suffix + "." + ext
        panel.allowedContentTypes = [UTType(filenameExtension: ext)!]
        guard panel.runModal() == .OK, let output = panel.url else { return }
        busy = true; toolReport = nil; mergeResult = nil; status = "Converting and checking…"
        DispatchQueue.global(qos: .userInitiated).async {
            do {
                let report: ToolReport
                switch task {
                case .pdf: report = try PresentationTools.pdfToPPT(input: source, output: output, fixedSize: fixed)
                case .resize: report = try PresentationTools.resize(input: source, output: output, fixedSize: fixed)
                case .notes: report = try PresentationTools.extractNotes(input: source, output: output)
                case .merge, .images, .media: return
                }
                DispatchQueue.main.async { toolReport = report; busy = false; status = "\(report.pages.count) slides created. Checks passed; review the appearance and the warnings in the report." }
            } catch {
                let log = PresentationTools.logFailure(output: output, error: error)
                DispatchQueue.main.async { busy = false; status = "STOPPED: " + error.localizedDescription + "\nLog: " + log }
            }
        }
    }

    // MARK: Results

    @ViewBuilder private var resultButtons: some View {
        if function == .merge, let mergeResult {
            HStack {
                Button("Show in Finder") { NSWorkspace.shared.activateFileViewerSelecting([mergeResult]) }
                Button("Open in PowerPoint") { openInPowerPoint(mergeResult) }
                Button("Checks per file") { showChecks = true }
                if let report = ReportStore.file(for: mergeResult, ".report.txt") { Button("Open report") { NSWorkspace.shared.open(report) } }
            }
        } else if function != .merge, let toolReport {
            let output = URL(fileURLWithPath: toolReport.output)
            HStack {
                Button("Show in Finder") { NSWorkspace.shared.activateFileViewerSelecting([output]) }
                Button("Open") { NSWorkspace.shared.open(output) }
                if let report = ReportStore.file(for: output, ".report.json") { Button("Open report") { NSWorkspace.shared.open(report) } }
            }
        }
    }

    private func reportDetails(_ report: ToolReport) -> some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 8) {
                ForEach(report.checks, id: \.self) { Text("✓ " + $0) }
                ForEach(report.pages.filter { !$0.warnings.isEmpty }, id: \.sourcePage) { page in
                    Text("Slide \(page.sourcePage): " + page.warnings.joined(separator: " ")).foregroundStyle(.orange)
                }
                ForEach(report.limitations, id: \.self) { Text($0).font(.caption).foregroundStyle(.secondary) }
            }.frame(maxWidth: .infinity, alignment: .leading)
        }
    }

    private func openInPowerPoint(_ url: URL) {
        guard let app = NSWorkspace.shared.urlForApplication(withBundleIdentifier: PowerPointSave.bundleID) else { status = "Microsoft PowerPoint was not found."; return }
        NSWorkspace.shared.open([url], withApplicationAt: app, configuration: NSWorkspace.OpenConfiguration()) { _, error in
            if let error { Task { @MainActor in status = error.localizedDescription } }
        }
    }
}

struct ChecksSheet: View {
    let validation: [FileValidation]
    let close: () -> Void
    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text("Checks per file").font(.title2.bold())
            Text("These checks are structural. They do not certify visual fidelity or playback in PowerPoint.").foregroundStyle(.secondary)
            ScrollView {
                VStack(alignment: .leading, spacing: 18) {
                    ForEach(Array(validation.enumerated()), id: \.offset) { _, check in
                        VStack(alignment: .leading, spacing: 6) {
                            Text(check.file).font(.headline).textSelection(.enabled)
                            Text(check.issues.isEmpty ? "Structural checks passed · review pending" : "IMPORT NOT CORRECT").foregroundStyle(check.issues.isEmpty ? Color.primary : Color.red)
                            Text("\(check.checkedSlides) slides · \(check.slidesWithAnimation) with animation · \(check.binaryResourcesChecked) resources verified")
                            ForEach(check.issues, id: \.self) { Text($0).foregroundStyle(.red) }
                            ForEach(check.needsReview, id: \.self) { Text($0).font(.caption) }
                        }
                        Divider()
                    }
                }
            }
            Button("Close", action: close).keyboardShortcut(.cancelAction)
        }.padding(24).frame(width: 700, height: 520)
    }
}

/// A newer version: what is new, and the user's choice.
struct UpdateSheet: View {
    let release: Updater.Release
    let install: () -> Void, later: () -> Void, skip: () -> Void
    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text("PPT Show Tools \(release.versionText) is available").font(.title2.bold())
            Text("You have version \(Updater.currentVersion). The update is downloaded from GitHub, its signature and checksum are checked, and the app restarts.").foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
            ScrollView { Text(Updater.plainNotes(release.notes)).font(.callout).frame(maxWidth: .infinity, alignment: .leading).textSelection(.enabled) }
                .frame(height: 260).padding(8).background(Color(nsColor: .textBackgroundColor)).clipShape(RoundedRectangle(cornerRadius: 6))
            HStack {
                Button("Skip this version", action: skip)
                Spacer()
                Button("Not now", action: later).keyboardShortcut(.cancelAction)
                Button("Install", action: install).keyboardShortcut(.defaultAction)
            }
        }.padding(24).frame(width: 560)
    }
}

struct SettingsSheet: View {
    @AppStorage("slideSize") private var sizeChoice = SlideSizeChoice.automatic.rawValue
    @AppStorage("checkUpdates") private var checkUpdates = true
    @AppStorage("customWidth") private var customWidth = 1920
    @AppStorage("customHeight") private var customHeight = 1080
    @State private var widthText = ""
    @State private var heightText = ""
    let close: () -> Void
    var checkNow: () -> Void = {}
    /// Applied as it is typed (not only on Return), and typing selects Custom.
    private func pixelField(_ title: String, value: Binding<Int>, text: Binding<String>) -> some View {
        TextField(title, text: text).frame(width: 80)
            .onAppear { text.wrappedValue = String(value.wrappedValue) }
            .onChange(of: text.wrappedValue) {
                let digits = text.wrappedValue.filter(\.isNumber)
                if digits != text.wrappedValue { text.wrappedValue = digits }
                guard let number = Int(digits), number != value.wrappedValue else { return }
                value.wrappedValue = number
                sizeChoice = SlideSizeChoice.custom.rawValue
            }
    }
    private var customValid: Bool { SlideSizeChoice.pixelRange.contains(customWidth) && SlideSizeChoice.pixelRange.contains(customHeight) }
    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            Text("Settings").font(.title2.bold())
            Text("Slide size").font(.headline)
            Picker("Slide size", selection: $sizeChoice) {
                ForEach(SlideSizeChoice.allCases) { Text($0.title).tag($0.rawValue) }
            }.pickerStyle(.radioGroup).labelsHidden()
            HStack {
                pixelField("Width", value: $customWidth, text: $widthText)
                Text("×")
                pixelField("Height", value: $customHeight, text: $heightText)
                Text("px")
                if customValid { Text(String(format: "%.2f × %.2f in", Double(customWidth) / 96, Double(customHeight) / 96)).foregroundStyle(.secondary) }
            }
            if sizeChoice == SlideSizeChoice.custom.rawValue && !customValid {
                Text("Each side must be between 96 and 5376 px.").foregroundStyle(.red)
            }
            Text("Automatic keeps the size every presentation shares (or their common proportion, at the largest size); with mixed proportions it uses 16:9. Typing a size selects Custom. Every presentation keeps its design at the chosen size: the content is scaled as a whole, without stretching or cropping, and centred; only the background extends into the new margins (photos with their own colours, videos with a blurred copy). Pixels are measured as in PowerPoint, at 96 per inch.")
                .font(.caption).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
            Text("Updates").font(.headline)
            HStack {
                Toggle("Check for updates automatically", isOn: $checkUpdates).toggleStyle(.checkbox)
                Spacer()
                Button("Check now", action: checkNow)
            }
            HStack(spacing: 4) {
                Text("PPT Show Tools \(Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? "") · David Redondo García ·")
                    .font(.caption).foregroundStyle(.secondary)
                Link("github.com/mentirosodiyei/PPT-Show-Tools", destination: URL(string: "https://github.com/mentirosodiyei/PPT-Show-Tools")!).font(.caption)
            }
            HStack { Spacer(); Button("Done", action: close).keyboardShortcut(.defaultAction) }
        }.padding(24).frame(width: 480)
    }
}

/// macOS restores the last window frame. Version 0.7.0 could save a window taller
/// than the screen, which hid the controls and pushed sheets off screen; a frame
/// that does not fit the visible screen is replaced by the default size, centred.
struct WindowFitter: NSViewRepresentable {
    /// Set when saved frames were just forgotten: open once at the default size.
    static let resetPendingKey = "windowFrameResetPending"
    final class Probe: NSView {
        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            DispatchQueue.main.async { [weak self] in
                guard let window = self?.window, let screen = window.screen ?? NSScreen.main else { return }
                let visible = screen.visibleFrame
                let pending = UserDefaults.standard.bool(forKey: WindowFitter.resetPendingKey)
                UserDefaults.standard.removeObject(forKey: WindowFitter.resetPendingKey)
                // A maximised or full-screen window is the user's choice; only an
                // off-screen frame or the one-time reset is corrected.
                guard !window.styleMask.contains(.fullScreen), pending || !visible.intersects(window.frame) || window.frame.height > visible.height + 1 else { return }
                let size = NSSize(width: min(850, visible.width), height: min(650 + window.frame.height - window.contentLayoutRect.height, visible.height))
                window.setFrame(NSRect(x: visible.midX - size.width / 2, y: visible.midY - size.height / 2, width: size.width, height: size.height), display: true)
            }
        }
    }
    func makeNSView(context: Context) -> NSView { Probe() }
    func updateNSView(_ nsView: NSView, context: Context) {}
}
