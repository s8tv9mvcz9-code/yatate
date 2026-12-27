package jp.yatate.ime

import kotlin.math.min
import kotlin.math.roundToInt

/// 鍵盤の高さ。端末の種類ではなく、画面の大きさだけで決める。
object Takasa {
    /// 作業帯・五段の行の鍵・下の段を合はせた、指で打ちよい高さ（dp。iPhone の鍵盤と同じ位）。
    const val YOI = 340f

    /// 画面の縦に対する上限。書いてゐる欄が必ず見えるやうに残す。
    const val TATE = 0.50f
    const val YOKO = 0.60f

    fun kimeru(haba: Int, takasa: Int, density: Float): Int {
        val jougen = takasa * if (haba > takasa) YOKO else TATE
        return min(YOI * density, jougen).roundToInt()
    }
}
