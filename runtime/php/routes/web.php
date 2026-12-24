<?php

use Byteprint\Runtime\__NS__\PageController;
use Illuminate\Support\Facades\Route;

Route::get('/byteprint/wrapper', [PageController::class, 'wrapper'])->defaults('place', 'dashboard');
Route::get('/public/{path}', [PageController::class, 'shared'])->where('path', '.*');
Route::get('/fs/{path}', [PageController::class, 'stored'])->where('path', '.*');
