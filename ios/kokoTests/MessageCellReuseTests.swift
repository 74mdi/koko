import XCTest
@testable import koko

/// A table row is reused. A cell that drew a picture for one message must not still be holding it when it is
/// configured for a message without one - the defect this guards against is a recycled row showing the previous
/// message's picture under the new message's text.
final class MessageCellReuseTests: XCTestCase {
    func testAPictureDoesNotSurviveIntoTheNextMessage() {
        let cell = MessageCell()
        // Drawn rather than taken from a symbol: UIImage(systemName:) needs iOS 13 and this app targets iOS 12,
        // so the test target could not compile with it and the whole suite was cancelled before it ran.
        let image = UIGraphicsImageRenderer(size: CGSize(width: 240, height: 160)).image { ctx in
            UIColor.systemBlue.setFill(); ctx.fill(CGRect(x: 0, y: 0, width: 240, height: 160))
        }
        cell.showPicture(image, name: "koko-mark.png", bytes: 74, color: .white)
        XCTAssertFalse(cell.pictureIsHidden, "the picture should be showing for the message that has one")
        XCTAssertNotNil(cell.pictureImage)
        // The next message on this row has no file at all.
        cell.clearFile()
        XCTAssertTrue(cell.pictureIsHidden)
        XCTAssertNil(cell.pictureImage)
        XCTAssertTrue(cell.cardIsHidden)
    }

    /// A picture taller than the cap is drawn at the cap, measured in points rather than compared in a screenshot.
    /// The image is tall on purpose (400x1200): at a 343-point row it wants about 1029 points of height, so a 240-point
    /// draw can only come from the cap. A 1200x800 image would come out at about 229 points with no cap at all, which
    /// is a frame that cannot fail.
    func testALargePictureIsCappedAtTwoHundredAndFortyPoints() {
        let cell = MessageCell()
        cell.frame = CGRect(x: 0, y: 0, width: 375, height: 600)
        let big = UIGraphicsImageRenderer(size: CGSize(width: 400, height: 1200)).image { ctx in
            UIColor.systemBlue.setFill(); ctx.fill(CGRect(x: 0, y: 0, width: 400, height: 1200))
        }
        cell.showPicture(big, name: "koko-big.png", bytes: 1_000, color: .white)
        cell.layoutIfNeeded()
        XCTAssertLessThanOrEqual(cell.pictureDrawnHeight, 240.0001, "a large picture is drawn taller than the 240-point cap")
        XCTAssertGreaterThan(cell.pictureDrawnHeight, 0, "the picture was not laid out at all, so the cap was never tested")
        // Fill the column, not fit inside it: a portrait picture must be as wide as the message column and cropped by
        // the cap, which is the rule all four clients share. Fit drew it as a ribbon in the middle of a gap.
        XCTAssertEqual(cell.pictureDrawnWidth, cell.pictureColumnWidth, accuracy: 0.5, "the picture does not fill the column")
        XCTAssertEqual(cell.pictureDrawnHeight, 240, accuracy: 0.5, "a 400x1200 picture at a 343-point column should be exactly at the cap")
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
