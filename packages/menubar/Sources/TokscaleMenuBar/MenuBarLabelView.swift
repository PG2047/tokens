import AppKit
import SwiftUI
import TokscaleMenuBarCore

struct MenuBarLabelView: View {
    let image: NSImage?

    var body: some View {
        if let image {
            Image(nsImage: image)
        } else {
            Image(systemName: "chart.bar.xaxis")
        }
    }
}

enum MenuBarBadgeRenderer {
    // Claude on top, Codex below — each glanced at its 5h (session) window.
    private static let providerIDs = ["claude", "codex"]

    @MainActor
    static func image(for summary: TokscaleSummary?) -> NSImage? {
        guard let summary else { return nil }
        let rows = rows(for: summary)
        guard !rows.isEmpty else { return nil }

        let badge = MenuBarBadge(rows: rows, stale: summary.stale)
        let renderer = ImageRenderer(content: badge)
        renderer.scale = NSScreen.main?.backingScaleFactor ?? 2
        guard let image = renderer.nsImage else {
            return nil
        }
        // Non-template so the colored urgency bars show. The % is black with a
        // light halo so it stays legible on light or dark menu bars.
        image.isTemplate = false
        return image
    }

    private static func rows(for summary: TokscaleSummary) -> [MenuBarBadgeRow] {
        var rows = providerIDs.compactMap { id -> MenuBarBadgeRow? in
            guard let window = QuotaGlance.sessionWindow(forProvider: id, in: summary.quota) else {
                return nil
            }
            return MenuBarBadgeRow(remainingPercent: window.remainingPercent)
        }
        // Keep the badge from going blank when quota exists but neither Claude
        // nor Codex exposed a session window.
        if rows.isEmpty, let constrained = QuotaGlance.mostConstrained(in: summary.quota) {
            rows.append(MenuBarBadgeRow(remainingPercent: constrained.remainingPercent))
        }
        return rows
    }
}

private struct MenuBarBadgeRow: Identifiable {
    let id = UUID()
    let remainingPercent: Double

    var remainingFraction: Double { min(max(remainingPercent / 100, 0), 1) }
    var percent: Int { Int(remainingPercent.rounded()) }

    var color: Color {
        switch QuotaGlance.urgency(remainingPercent: remainingPercent) {
        case .healthy: return .green
        case .warning: return .yellow
        case .critical: return .red
        case .depleted: return .gray
        }
    }
}

private struct MenuBarBadge: View {
    let rows: [MenuBarBadgeRow]
    let stale: Bool

    var body: some View {
        VStack(alignment: .leading, spacing: 1) {
            ForEach(rows) { row in
                MenuBarBadgeRowView(row: row)
            }
        }
        .padding(.horizontal, 1)
        .opacity(stale ? 0.45 : 1.0)
    }
}

private struct MenuBarBadgeRowView: View {
    let row: MenuBarBadgeRow

    var body: some View {
        HStack(spacing: 3) {
            ZStack(alignment: .leading) {
                Capsule()
                    .fill(row.color.opacity(0.30))
                    .frame(width: 20, height: 4)
                Capsule()
                    .fill(row.color)
                    .frame(width: 20 * row.remainingFraction, height: 4)
            }
            Text("\(row.percent)%")
                .frame(width: 26, alignment: .trailing)
                .foregroundStyle(Color.black)
                .shadow(color: .white.opacity(0.9), radius: 0.6)
                .shadow(color: .white.opacity(0.6), radius: 1.2)
        }
        .font(.system(size: 9, weight: .semibold))
        .monospacedDigit()
        .frame(height: 10)
    }
}
