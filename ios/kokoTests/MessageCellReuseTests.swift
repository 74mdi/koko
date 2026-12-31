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

    /// A picture taller than the cap is drawn at the cap, measured in points rather than compared in a screenshot:
    /// a 1200x800 image at a 375-point row wants 250 points of height, so anything over 240 is the cap not applying.
    func testALargePictureIsCappedAtTwoHundredAndFortyPoints() {
        let cell = MessageCell()
        cell.frame = CGRect(x: 0, y: 0, width: 375, height: 600)
        let big = UIGraphicsImageRenderer(size: CGSize(width: 1200, height: 800)).image { ctx in
            UIColor.systemBlue.setFill(); ctx.fill(CGRect(x: 0, y: 0, width: 1200, height: 800))
        }
        cell.showPicture(big, name: "koko-big.png", bytes: 1_000, color: .white)
        cell.layoutIfNeeded()
        XCTAssertLessThanOrEqual(cell.pictureDrawnHeight, 240.0001, "a large picture is drawn taller than the 240-point cap")
        XCTAssertGreaterThan(cell.pictureDrawnHeight, 0, "the picture was not laid out at all, so the cap was never tested")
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
