<?php

use Byteprint\Runtime\__NS__\PageController;
use Illuminate\Support\Facades\Route;

Route::match(['GET', 'PUT'], '/byteprint/eggs', [PageController::class, 'eggs']);
Route::get('/byteprint/wrapper', [PageController::class, 'wrapper'])->defaults('place', 'admin');
Route::match(['GET', 'POST', 'PATCH', 'PUT', 'DELETE'], '/page/{target?}/{id?}', [PageController::class, 'page'])->name('page');
