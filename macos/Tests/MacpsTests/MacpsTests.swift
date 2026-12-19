import XCTest
@testable import Macps

final class FormatTests: XCTestCase {
    func testPathAbbreviation() {
        let saved = Format.homeDirectory
        defer { Format.homeDirectory = saved }
        Format.homeDirectory = "/Users/demo"
        XCTAssertEqual(Format.path("/Users/demo"), "~")
        XCTAssertEqual(Format.path("/Users/demo/Developer/app"), "~/Developer/app")
        XCTAssertEqual(Format.path("/Users/demonstration"), "/Users/demonstration")
        XCTAssertEqual(Format.path("/opt/homebrew"), "/opt/homebrew")
    }

    func testStatus() {
        XCTAssertNotEqual(Format.status("Runnable"), "Runnable")
        XCTAssertEqual(Format.status("Weird"), "Weird")
    }
}

@MainActor
final class StoreTests: XCTestCase {
    func testSortKeyMapping() {
        // CPU 默认从大到小：表头显示降序时不需要反转
        var (key, reverse) = ProcessStore.sortKey(for: [KeyPathComparator(\ProcessRow.cpu, order: .reverse)])
        XCTAssertEqual(key, .cpu)
        XCTAssertFalse(reverse)
        (key, reverse) = ProcessStore.sortKey(for: [KeyPathComparator(\ProcessRow.cpu, order: .forward)])
        XCTAssertTrue(reverse)
        // 名称默认从小到大
        (key, reverse) = ProcessStore.sortKey(for: [KeyPathComparator(\ProcessRow.name, order: .forward)])
        XCTAssertEqual(key, .name)
        XCTAssertFalse(reverse)
        (key, _) = ProcessStore.sortKey(for: [KeyPathComparator(\ProcessRow.directory)])
        XCTAssertEqual(key, .directory)
    }

    func testDirectoryDisambiguation() {
        let saved = Format.homeDirectory
        defer { Format.homeDirectory = saved }
        Format.homeDirectory = "/Users/demo"
        let groups = DirectoryGroup.disambiguated([
            DirectoryGroup(path: "/Users/demo/a/api", count: 2, displayName: ""),
            DirectoryGroup(path: "/Users/demo/b/api", count: 1, displayName: ""),
            DirectoryGroup(path: "/Users/demo/web", count: 1, displayName: ""),
            DirectoryGroup(path: "/Users/demo", count: 3, displayName: ""),
        ])
        XCTAssertEqual(groups.map(\.displayName), ["a/api", "b/api", "web", "~"])
    }
}

final class EngineTests: XCTestCase {
    func testDemoEngineRoundTrip() async throws {
        let engine = try XCTUnwrap(ProcessEngine(source: .demo("default")))
        var query = ProcessQuery()
        query.scope = .background
        let result = await engine.refresh(query)
        XCTAssertFalse(result.rows.isEmpty)
        XCTAssertTrue(result.rows.allSatisfy { $0.process.isBackground && $0.process.kind == .commandLine })
        XCTAssertEqual(result.counts[.background], result.rows.count)
        XCTAssertFalse(result.directories.isEmpty)

        query.filter = "vite"
        let filtered = await engine.query(query)
        XCTAssertEqual(filtered.rows.map(\.process.name), ["node"])
        XCTAssertTrue(filtered.rows[0].process.cwd?.hasSuffix("/Developer/storefront") ?? false)

        query.filter = ""
        query.scope = .all
        query.tree = true
        let tree = await engine.query(query)
        XCTAssertTrue(tree.rows.contains { $0.depth > 0 })
    }

    func testLiveEngine() async throws {
        let engine = try XCTUnwrap(ProcessEngine(source: .live))
        var query = ProcessQuery()
        query.scope = .all
        let result = await engine.refresh(query)
        XCTAssertGreaterThan(result.rows.count, 10)
    }

    func testUnknownScenarioFails() {
        XCTAssertNil(ProcessEngine(source: .demo("does-not-exist")))
    }
}
