//
//  SasayakiTranscriber.swift
//  Hoshi Reader
//
//  Copyright © 2026 Manhhao.
//  SPDX-License-Identifier: GPL-3.0-or-later
//

import AVFoundation
import Foundation
import Speech

@available(macOS 26.0, *)
struct SasayakiTranscriber {
    enum TranscriptionError: Error {
        case localeUnavailable
    }
    
    static func clip(_ file: AVAudioFile, from start: Double, to end: Double, at url: URL) throws {
        let format = file.processingFormat
        let output = try AVAudioFile(forWriting: url, settings: format.settings,
                                     commonFormat: format.commonFormat, interleaved: format.isInterleaved)
        let limit = min(file.length, AVAudioFramePosition(end * format.sampleRate))
        file.framePosition = AVAudioFramePosition(start * format.sampleRate)
        let buffer = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: 65536)!
        while file.framePosition < limit {
            try Task.checkCancellation()
            try file.read(into: buffer, frameCount: AVAudioFrameCount(min(65536, limit - file.framePosition)))
            if buffer.frameLength == 0 { break }
            try output.write(from: buffer)
        }
    }

    static func transcribe(
        file: AVAudioFile,
        from startTime: Double,
        onDownload: @escaping @MainActor (Double) -> Void,
        onTokens: ([SasayakiToken], Double) -> Void
    ) async throws {
        guard let locale = await SpeechTranscriber.supportedLocales.first(where: {
            $0.identifier(.bcp47).lowercased().hasPrefix("ja")
        }) else {
            throw TranscriptionError.localeUnavailable
        }
        
        let transcriber = SpeechTranscriber(
            locale: locale,
            transcriptionOptions: [],
            reportingOptions: [],
            attributeOptions: [.audioTimeRange]
        )
        var analyzer: SpeechAnalyzer?
        do {
            try await AssetInventory.reserve(locale: locale)
            if let request = try await AssetInventory.assetInstallationRequest(supporting: [transcriber]) {
                let observation = request.progress.observe(\.fractionCompleted, options: [.initial, .new]) { progress, _ in
                    let fraction = progress.fractionCompleted
                    Task { @MainActor in onDownload(fraction) }
                }
                defer { observation.invalidate() }
                try await request.downloadAndInstall()
            }
            analyzer = try await SpeechAnalyzer(
                inputAudioFile: file,
                modules: [transcriber],
                finishAfterFile: true
            )
            for try await result in transcriber.results {
                try Task.checkCancellation()
                guard result.isFinal else {
                    continue
                }
                let tokens = result.text.runs.compactMap { run -> SasayakiToken? in
                    guard let range = run.audioTimeRange else {
                        return nil
                    }
                    return SasayakiToken(
                        text: String(result.text.characters[run.range]),
                        start: startTime + range.start.seconds,
                        end: startTime + range.end.seconds
                    )
                }
                onTokens(tokens, startTime + result.range.end.seconds)
            }
        } catch {
            await analyzer?.cancelAndFinishNow()
            throw error
        }
        await analyzer?.cancelAndFinishNow()
    }
}
