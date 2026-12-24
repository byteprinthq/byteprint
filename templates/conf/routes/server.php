<?php

use {appcontext}\HelloController;
use Illuminate\Support\Facades\Route;

Route::get('/hello', HelloController::class);
