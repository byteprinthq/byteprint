<?php

use Byteprint\Runtime\__NS__\PageController;
use Illuminate\Support\Facades\Route;

Route::get('/byteprint/shown', [PageController::class, 'shown']);
