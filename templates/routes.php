<?php

use Illuminate\Support\Facades\Route;

// GET /api/client/extensions/__ID__/status, for signed-in users.
Route::get('/status', fn () => ['message' => '__NAME__ works.'])->name('status');
