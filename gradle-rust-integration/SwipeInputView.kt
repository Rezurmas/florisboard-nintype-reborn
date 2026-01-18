// ============================================================================
// SwipeInputView.kt - Custom View do przechwytywania surowych MotionEvent
// ============================================================================
//
// Ten plik zawiera niestandardowy View który:
// 1. Przechwytuje surowe MotionEvent z pełną precyzją
// 2. Obsługuje batched events (historię) dla ACTION_MOVE
// 3. Natychmiast przekazuje dane do Rust przez JNI
//
// UŻYCIE:
//   W layout XML:
//   <org.florisboard.libnative.SwipeInputView
//       android:id="@+id/swipeInputView"
//       android:layout_width="match_parent"
//       android:layout_height="match_parent" />
//
// ============================================================================

package org.florisboard.libnative

import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import android.util.AttributeSet
import android.util.Log
import android.view.MotionEvent
import android.view.View

/**
 * Custom View do przechwytywania gestów swipe z pełną precyzją.
 *
 * ## Batched Events
 *
 * Android batche'uje wiele zdarzeń ruchu w jedno `MotionEvent` dla wydajności.
 * Typowo dostajemy 60 eventów/sekundę, ale ekran sampeluje 120-240 Hz.
 *
 * ```
 * Bez historii:       Z historią:
 * ●────────●          ●──●──●──●──●
 * 2 punkty            5 punktów (lepsza precyzja!)
 * ```
 *
 * ## Wielodotyk (Multi-touch)
 *
 * Obsługujemy do 2 palców jednocześnie (Nintype dual-swipe).
 * Każdy palec ma unikalny `pointerId` przydzielony przez system.
 *
 * ```
 * ┌─────────────────────────────────────┐
 * │  Palec 0 (lewy)    Palec 1 (prawy) │
 * │       ●────────→        ←────────●  │
 * │    pointerId=0       pointerId=1   │
 * └─────────────────────────────────────┘
 * ```
 *
 * ## Przepływ danych
 *
 * ```
 * MotionEvent → extractAllPoints() → NativeGesture.onTouchEvent() → Rust
 * ```
 */
class SwipeInputView @JvmOverloads constructor(
    context: Context,
    attrs: AttributeSet? = null,
    defStyleAttr: Int = 0
) : View(context, attrs, defStyleAttr) {

    companion object {
        private const val TAG = "SwipeInputView"
        
        // Akcje dotyku (mapowanie na Rust)
        const val ACTION_DOWN = 0
        const val ACTION_MOVE = 1
        const val ACTION_UP = 2
        const val ACTION_CANCEL = 3
    }

    /**
     * Listener dla zdarzeń swipe.
     */
    interface SwipeListener {
        fun onSwipeStart(pointerId: Int, x: Float, y: Float)
        fun onSwipeMove(pointerId: Int, x: Float, y: Float)
        fun onSwipeEnd(pointerId: Int, x: Float, y: Float)
        fun onSwipeCancel(pointerId: Int)
    }

    var swipeListener: SwipeListener? = null

    // Ścieżki do rysowania (debug visualization)
    private val paths = mutableMapOf<Int, Path>()
    private val pathPaint = Paint().apply {
        color = 0x80FF5722.toInt() // Pomarańczowy, półprzezroczysty
        strokeWidth = 8f
        style = Paint.Style.STROKE
        strokeCap = Paint.Cap.ROUND
        strokeJoin = Paint.Join.ROUND
        isAntiAlias = true
    }

    // Czy rysować ślady gestów (debug mode)
    var drawTrails = true

    // Ostatnie pozycje dla każdego palca
    private val lastPositions = mutableMapOf<Int, Pair<Float, Float>>()

    // Statystyki
    private var totalPointsProcessed = 0L
    private var totalHistoricalPoints = 0L

    /**
     * Główna metoda obsługi dotyku.
     *
     * WAŻNE: Zwracamy `true` aby powiedzieć systemowi że konsumujemy event.
     * Jeśli zwrócimy `false`, nie dostaniemy kolejnych eventów!
     */
    override fun onTouchEvent(event: MotionEvent): Boolean {
        val actionMasked = event.actionMasked
        val actionIndex = event.actionIndex
        val pointerId = event.getPointerId(actionIndex)

        when (actionMasked) {
            MotionEvent.ACTION_DOWN, MotionEvent.ACTION_POINTER_DOWN -> {
                handleTouchDown(event, pointerId, actionIndex)
            }
            
            MotionEvent.ACTION_MOVE -> {
                // WAŻNE: ACTION_MOVE może zawierać dane dla WSZYSTKICH aktywnych palców!
                handleTouchMove(event)
            }
            
            MotionEvent.ACTION_UP, MotionEvent.ACTION_POINTER_UP -> {
                handleTouchUp(event, pointerId, actionIndex)
            }
            
            MotionEvent.ACTION_CANCEL -> {
                handleTouchCancel(event)
            }
        }

        // Odśwież widok (dla debug trails)
        if (drawTrails) {
            invalidate()
        }

        return true
    }

    /**
     * Obsługa TOUCH_DOWN.
     */
    private fun handleTouchDown(event: MotionEvent, pointerId: Int, actionIndex: Int) {
        val x = event.getX(actionIndex)
        val y = event.getY(actionIndex)
        val timestamp = event.eventTime

        Log.d(TAG, "TOUCH_DOWN: pointer=$pointerId, pos=($x, $y)")

        // Inicjalizuj ścieżkę dla wizualizacji
        paths[pointerId] = Path().apply {
            moveTo(x, y)
        }
        lastPositions[pointerId] = Pair(x, y)

        // Przekaż do Rust
        NativeGesture.onTouchDown(pointerId, x, y, timestamp)

        // Callback
        swipeListener?.onSwipeStart(pointerId, x, y)
    }

    /**
     * Obsługa TOUCH_MOVE z historią (batched events).
     *
     * ## Dlaczego historia jest ważna?
     *
     * Android batche'uje eventy dla wydajności. Między dwoma wywołaniami
     * onTouchEvent() może być wiele próbek z ekranu dotykowego.
     *
     * ```kotlin
     * // BEZ historii - tracimy precyzję:
     * val x = event.getX(pointerIndex)  // Tylko ostatnia próbka!
     *
     * // Z historią - pełna precyzja:
     * for (h in 0 until event.historySize) {
     *     val hx = event.getHistoricalX(pointerIndex, h)
     *     // Każda próbka z ekranu!
     * }
     * ```
     *
     * ## Multi-touch w ACTION_MOVE
     *
     * W przeciwieństwie do DOWN/UP, ACTION_MOVE zawiera dane dla WSZYSTKICH
     * aktywnych palców, nie tylko jednego.
     */
    private fun handleTouchMove(event: MotionEvent) {
        val pointerCount = event.pointerCount
        val historySize = event.historySize

        // Iteruj przez wszystkie aktywne palce
        for (pointerIndex in 0 until pointerCount) {
            val pointerId = event.getPointerId(pointerIndex)
            val path = paths[pointerId]

            // 1. Najpierw przetwórz punkty historyczne (starsze)
            for (h in 0 until historySize) {
                val hx = event.getHistoricalX(pointerIndex, h)
                val hy = event.getHistoricalY(pointerIndex, h)
                val hTime = event.getHistoricalEventTime(h)

                // Przekaż do Rust
                NativeGesture.onTouchMove(pointerId, hx, hy, hTime)

                // Aktualizuj ścieżkę
                path?.lineTo(hx, hy)

                totalHistoricalPoints++
            }

            // 2. Potem przetwórz bieżący punkt (najnowszy)
            val x = event.getX(pointerIndex)
            val y = event.getY(pointerIndex)
            val timestamp = event.eventTime

            // Przekaż do Rust
            NativeGesture.onTouchMove(pointerId, x, y, timestamp)

            // Aktualizuj ścieżkę
            path?.lineTo(x, y)
            lastPositions[pointerId] = Pair(x, y)

            // Callback
            swipeListener?.onSwipeMove(pointerId, x, y)

            totalPointsProcessed++
        }

        // Log statystyki co 100 punktów
        if (totalPointsProcessed % 100 == 0L) {
            val ratio = if (totalPointsProcessed > 0) {
                (totalHistoricalPoints.toFloat() / totalPointsProcessed * 100).toInt()
            } else 0
            Log.v(TAG, "Points: $totalPointsProcessed, Historical: $totalHistoricalPoints ($ratio% extra precision)")
        }
    }

    /**
     * Obsługa TOUCH_UP.
     */
    private fun handleTouchUp(event: MotionEvent, pointerId: Int, actionIndex: Int) {
        val x = event.getX(actionIndex)
        val y = event.getY(actionIndex)
        val timestamp = event.eventTime

        Log.d(TAG, "TOUCH_UP: pointer=$pointerId, pos=($x, $y)")

        // Przekaż do Rust
        NativeGesture.onTouchUp(pointerId, x, y, timestamp)

        // Callback
        swipeListener?.onSwipeEnd(pointerId, x, y)

        // Cleanup
        lastPositions.remove(pointerId)
        
        // Animuj zanikanie ścieżki
        if (drawTrails) {
            postDelayed({
                paths.remove(pointerId)
                invalidate()
            }, 500)
        }
    }

    /**
     * Obsługa TOUCH_CANCEL.
     *
     * Wywoływane gdy system przejmuje dotyk (np. gesture navigation).
     */
    private fun handleTouchCancel(event: MotionEvent) {
        Log.d(TAG, "TOUCH_CANCEL: all pointers")

        // Anuluj wszystkie aktywne gesty
        for ((pointerId, _) in lastPositions) {
            NativeGesture.onTouchCancel(pointerId)
            swipeListener?.onSwipeCancel(pointerId)
        }

        // Cleanup
        paths.clear()
        lastPositions.clear()
        invalidate()
    }

    /**
     * Rysuje ślady gestów (debug visualization).
     */
    override fun onDraw(canvas: Canvas) {
        super.onDraw(canvas)

        if (drawTrails) {
            for ((pointerId, path) in paths) {
                // Różne kolory dla różnych palców
                pathPaint.color = when (pointerId) {
                    0 -> 0x80FF5722.toInt() // Pomarańczowy
                    1 -> 0x802196F3.toInt() // Niebieski
                    else -> 0x804CAF50.toInt() // Zielony
                }
                canvas.drawPath(path, pathPaint)
            }
        }
    }

    /**
     * Czyści wszystkie ścieżki i resetuje stan.
     */
    fun clearTrails() {
        paths.clear()
        lastPositions.clear()
        invalidate()
    }

    /**
     * Zwraca statystyki przetwarzania.
     */
    fun getStats(): String {
        val ratio = if (totalPointsProcessed > 0) {
            (totalHistoricalPoints.toFloat() / totalPointsProcessed * 100).toInt()
        } else 0
        return "Total: $totalPointsProcessed, Historical: $totalHistoricalPoints ($ratio% extra)"
    }
}

// ============================================================================
// JNI Bindings
// ============================================================================

/**
 * Native bindings dla obsługi gestów.
 *
 * Te funkcje są zaimplementowane w Rust (lib.rs).
 */
object NativeGesture {
    
    init {
        System.loadLibrary("fl_native")
    }

    /**
     * Wywołane gdy palec dotyka ekranu.
     *
     * @param pointerId Unikalny ID palca (0 lub 1 dla dual-swipe)
     * @param x Pozycja X w pikselach
     * @param y Pozycja Y w pikselach
     * @param timestamp Czas zdarzenia w ms (od boot)
     */
    @JvmStatic
    external fun onTouchDown(pointerId: Int, x: Float, y: Float, timestamp: Long)

    /**
     * Wywołane gdy palec się porusza.
     *
     * Może być wywołane wiele razy dla batched events.
     */
    @JvmStatic
    external fun onTouchMove(pointerId: Int, x: Float, y: Float, timestamp: Long)

    /**
     * Wywołane gdy palec opuszcza ekran.
     */
    @JvmStatic
    external fun onTouchUp(pointerId: Int, x: Float, y: Float, timestamp: Long)

    /**
     * Wywołane gdy gest jest anulowany (np. przez system).
     */
    @JvmStatic
    external fun onTouchCancel(pointerId: Int)

    /**
     * Odpytuje o wyniki wyszukiwania (non-blocking).
     *
     * @return Tablica sugestii słów, lub pusta tablica jeśli brak wyników.
     */
    @JvmStatic
    external fun pollSearchResults(): Array<String>
}
