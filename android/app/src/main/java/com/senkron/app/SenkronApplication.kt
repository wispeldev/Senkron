package com.senkron.app

import android.app.Application
import com.senkron.app.sync.LanSyncEngine

class SenkronApplication : Application() {
    val syncEngine: LanSyncEngine by lazy {
        LanSyncEngine(this)
    }
}
