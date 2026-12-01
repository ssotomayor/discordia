package com.discordia.app.core

import com.discordia.app.model.Node
import com.discordia.app.ui.AppViewModel
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class ArenaTest {
    // The arena `ffi::project::flatten` makes of `Paragraph[Text "a ", Bold[Text "b"]], Rule`.
    private val paragraphAndRule = listOf(
        ArenaNode(ArenaKind.Paragraph, firstChild = 2, childCount = 2),
        ArenaNode(ArenaKind.Rule, firstChild = 4),
        ArenaNode(ArenaKind.Text, text = "a ", firstChild = 4),
        ArenaNode(ArenaKind.Bold, firstChild = 4, childCount = 1),
        ArenaNode(ArenaKind.Text, text = "b", firstChild = 5),
    )

    @Test
    fun anArenaBecomesTheTreeItWasFlattenedFrom() {
        assertEquals(
            listOf(Node.Paragraph(listOf(Node.Text("a "), Node.Bold(listOf(Node.Text("b"))))), Node.Rule),
            markupTree(paragraphAndRule, 2),
        )
    }

    @Test
    fun onlyTheFirstRootsAreTopLevel() {
        assertEquals(listOf(Node.Paragraph(listOf(Node.Text("a "), Node.Bold(listOf(Node.Text("b")))))), markupTree(paragraphAndRule, 1))
        assertEquals(emptyList<Node>(), markupTree(emptyList(), 3))
    }

    @Test
    fun linksHeadingsAndListsKeepTheirAttributes() {
        val arena = listOf(
            ArenaNode(ArenaKind.Heading, level = 2, firstChild = 3, childCount = 1),
            ArenaNode(ArenaKind.List, start = 3, firstChild = 4, childCount = 1),
            ArenaNode(ArenaKind.CodeBlock, text = "fn main() {}", firstChild = 5),
            ArenaNode(ArenaKind.Link, href = "https://discordia.world", firstChild = 5, childCount = 1),
            ArenaNode(ArenaKind.Item, firstChild = 6, childCount = 1),
            ArenaNode(ArenaKind.Text, text = "site", firstChild = 7),
            ArenaNode(ArenaKind.Code, text = "x", firstChild = 7),
        )
        assertEquals(
            listOf(
                Node.Heading(2, listOf(Node.Link("https://discordia.world", listOf(Node.Text("site"))))),
                Node.ListBlock(3, listOf(Node.Item(listOf(Node.Code("x"))))),
                Node.CodeBlock("fn main() {}"),
            ),
            markupTree(arena, 3),
        )
    }

    @Test
    fun aChildPointingBackwardsIsDroppedRatherThanLooping() {
        val arena = listOf(ArenaNode(ArenaKind.Bold, firstChild = 0, childCount = 1))
        assertEquals(listOf(Node.Bold(emptyList())), markupTree(arena, 1))
    }

    @Test
    fun cssColoursBecomeArgb() {
        assertEquals(0xFFFF8800L, cssColor("#ff8800", 0))
        assertEquals(0xFFFF8800L, cssColor(" #f80 ", 0))
        assertEquals(0xFFFF0000L, cssColor("hsl(0, 100%, 50%)", 0))
        assertEquals(FakeChat.signatureAccent("ana"), cssColor("hsl(131, 75%, 64%)", 0))
        assertEquals(7L, cssColor("rebeccapurple", 7))
        assertEquals(7L, cssColor("#12345", 7))
    }

    @Test
    fun theJoinFieldDialsOnlyWhatHasAScheme() {
        assertTrue(AppViewModel.joinsByAddress(" quic://key@1.2.3.4:7777 "))
        assertTrue(AppViewModel.joinsByAddress("wss://chat.example.org"))
        assertFalse(AppViewModel.joinsByAddress("purple-fox-42"))
        assertFalse(AppViewModel.joinsByAddress("Friday Game Night"))
    }
}
