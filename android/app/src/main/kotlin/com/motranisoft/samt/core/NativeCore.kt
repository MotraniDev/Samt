package com.motranisoft.samt.core

/** One request string in, one answer string out. See `rust/crates/samt-android`. */
fun interface CoreBridge {
    fun call(request: String): String
}

/** The Rust library. Loading it is the first use. */
object NativeCore : CoreBridge {
    init {
        System.loadLibrary("samt_android")
    }

    external override fun call(request: String): String
}
