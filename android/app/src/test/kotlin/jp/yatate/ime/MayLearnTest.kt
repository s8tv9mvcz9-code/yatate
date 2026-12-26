package jp.yatate.ime

import android.text.InputType
import android.view.inputmethod.EditorInfo
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

// 覚えてよい欄か — パスワード欄と「個人の学習をしないで」と頼まれた欄では覚えない。
class MayLearnTest {

    private val text = InputType.TYPE_CLASS_TEXT

    @Test
    fun 普通の欄では覚える() {
        assertTrue(mayLearn(text, 0))
        assertTrue(mayLearn(text or InputType.TYPE_TEXT_VARIATION_EMAIL_SUBJECT, 0))
    }

    @Test
    fun パスワード欄では覚えない() {
        assertFalse(mayLearn(text or InputType.TYPE_TEXT_VARIATION_PASSWORD, 0))
        assertFalse(mayLearn(text or InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD, 0))
        assertFalse(mayLearn(text or InputType.TYPE_TEXT_VARIATION_WEB_PASSWORD, 0))
        assertFalse(
            mayLearn(InputType.TYPE_CLASS_NUMBER or InputType.TYPE_NUMBER_VARIATION_PASSWORD, 0)
        )
    }

    @Test
    fun 学習しないでと頼まれた欄では覚えない() {
        assertFalse(mayLearn(text, EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING))
    }
}
