import Foundation

/// Where a chat list should land after its rows change, decided without a table.
///
/// The list is an array of message ids, oldest first, plus at most one marker that says "new messages" and sits above
/// the first message that was unread when the chat opened. A reload has to answer three questions: which row to
/// scroll to, how far to shift the offset afterwards so the reader's line stays where it was, and where the marker
/// belongs now. Those are decisions; UITableView only carries them out. Keeping them here means they can be compiled
/// and tested with a Swift toolchain alone - no Xcode, no simulator, no machine from a queue.
///
/// It exists because the list decided by row index on a reload it did not control, and threw
/// `NSInternalInconsistencyException` out of `-[UITableView _contentOffsetForScrollingToRowAtIndexPath:]` on a
/// simulator when the reload arrived with a file message in it (run 52901729912). The table threw; indexing a list
/// whose row count this screen does not own was the app's decision.
struct ChatScrollPlan: Equatable {
    /// What the person could see when the reload started.
    struct Reader: Equatable {
        /// The message at the top of the viewport, by id - not by row, because rows move.
        var topId: Int64?
        /// How far that message's top sits below the top of the viewport, in points.
        var topOffset: Double
        /// Whether the reader was at the newest message, within the caller's pixel slop. A threshold, never an
        /// equality: content that shifts by one point would otherwise stop a send from following the newest message.
        var atBottom: Bool

        init(topId: Int64?, topOffset: Double, atBottom: Bool) {
            self.topId = topId
            self.topOffset = topOffset
            self.atBottom = atBottom
        }
    }

    struct Row: Equatable {
        var section: Int
        var row: Int
    }

    enum Position: Equatable {
        /// Put the row at the top of the viewport and shift by `offsetShift`, which keeps a reader on the line they
        /// were reading.
        case top
        /// Put the row at the bottom, the way following the newest message does.
        case bottom
    }

    /// Where to land, or nil when there is nothing to land on (an empty list) or the reader's message is gone.
    var target: Row?
    var position: Position
    /// Points to add to the offset after landing, so the reader's message stays where it was on screen.
    var offsetShift: Double
    /// Where the "new messages" marker belongs in the new list, or nil when there is no marker.
    var markerRow: Int?

    /// - Parameters:
    ///   - ids: the new list, oldest first.
    ///   - markerRow: the marker's row in the *new* list, already re-found by its message id; nil for no marker.
    ///   - reader: where the person was, captured against the old list.
    static func plan(ids: [Int64], markerRow: Int?, reader: Reader) -> ChatScrollPlan {
        /// A marker splits the list into two sections: above it and below it. Row numbers are per section, which is
        /// the shape the table wants, so the conversion lives here rather than in the controller.
        func place(_ index: Int) -> Row {
            if let m = markerRow, index >= m { return Row(section: 1, row: index - m) }
            return Row(section: 0, row: index)
        }
        guard !ids.isEmpty else { return ChatScrollPlan(target: nil, position: .bottom, offsetShift: 0, markerRow: markerRow) }
        if reader.atBottom {
            return ChatScrollPlan(target: place(ids.count - 1), position: .bottom, offsetShift: 0, markerRow: markerRow)
        }
        if let top = reader.topId, let i = ids.firstIndex(of: top) {
            return ChatScrollPlan(target: place(i), position: .top, offsetShift: -reader.topOffset, markerRow: markerRow)
        }
        // The message the reader was on is gone, and they were not at the bottom: there is no honest place to put
        // them, so nothing is scrolled and the table keeps whatever the reload left.
        return ChatScrollPlan(target: nil, position: .top, offsetShift: 0, markerRow: markerRow)
    }
}
