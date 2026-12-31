import XCTest
@testable import koko

/// A table row is reused. A cell that drew a picture for one message must not still be holding it when it is
/// configured for a message without one - the defect this guards against is a recycled row showing the previous
/// message's picture under the new message's text.
final class MessageCellReuseTests: XCTestCase {
    func testAPictureDoesNotSurviveIntoTheNextMessage() {
        let cell = MessageCell()
        let image = UIImage(systemName: "star") ?? UIImage()
        cell.showPicture(image, name: "koko-mark.png", bytes: 74, color: .white)
        XCTAssertFalse(cell.pictureIsHidden, "the picture should be showing for the message that has one")
        XCTAssertNotNil(cell.pictureImage)
        // The next message on this row has no file at all.
        cell.clearFile()
        XCTAssertTrue(cell.pictureIsHidden)
        XCTAssertNil(cell.pictureImage)
        XCTAssertTrue(cell.cardIsHidden)
    }

    func testACardDoesNotSurviveEither() {
        let cell = MessageCell()
        cell.showFile("notes.pdf", bytes: 16, background: .black, color: .white)
        XCTAssertFalse(cell.cardIsHidden)
        cell.clearFile()
        XCTAssertTrue(cell.cardIsHidden)
        XCTAssertTrue(cell.pictureIsHidden)
    }
}
