package io.github.untypequicode.looty.api

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class TaskRulesTest {
    private fun task(perPerson: Boolean = false, done: Boolean = false, assignees: List<String> = emptyList(), ok: List<String> = emptyList(), wont: List<String> = emptyList()) =
        Task(id = "t", column_id = "c", title = "T", is_per_person = perPerson, is_completed = done, assignees = assignees, validations = ok, wont_do = wont)
    private fun sub(ok: List<String> = emptyList(), done: Boolean = false, wont: List<String> = emptyList()) = task(true, done, listOf("a", "b"), ok, wont)

    @Test fun aPartIsDoneForMeOnceValidated() {
        assertTrue(sub(ok = listOf("a")).doneFor("a"))
        assertFalse(sub(ok = listOf("a")).doneFor("b"))
        assertFalse(sub(ok = listOf("a"), wont = listOf("a")).doneFor("a"))
        assertTrue(sub(done = true).doneFor("b"))
        assertFalse(sub().doneFor(null))
    }

    @Test fun theParentIsValidatedForMeOnlyWhenOthersAreAwaited() {
        val mine = sub(ok = listOf("a"))
        assertTrue(task().togglesOnlyMine(listOf(mine), "a"))
        assertFalse(task().togglesOnlyMine(listOf(mine), "b"))
        assertFalse(task().togglesOnlyMine(listOf(mine, task()), "a"))
        assertFalse(task().togglesOnlyMine(listOf(sub(done = true)), "a"))
        assertTrue(task(ok = listOf("a")).togglesOnlyMine(listOf(sub()), "a"))
    }

    @Test fun togglingShowsTheRightStateAtOnce() {
        val mine = task().toggled(listOf(sub(ok = listOf("a"))), "a")
        assertEquals(listOf("a"), mine.validations)
        assertFalse(mine.is_completed)
        assertTrue(task().toggled(emptyList(), "a").is_completed)
        assertEquals(emptyList<String>(), sub(ok = listOf("a")).toggled(emptyList(), "a").validations)
        // « Je ne ferai pas » puis un appui : validée.
        assertTrue(sub(ok = listOf("a"), wont = listOf("a")).toggled(emptyList(), "a").doneFor("a"))
    }
}
