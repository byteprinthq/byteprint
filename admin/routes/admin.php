<?php

use Byteprint\Admin\Home;
use Illuminate\Support\Facades\Route;

// /api/admin/extensions/byteprint: the panel lets only root administrators in.
Route::get('/notes', [Home::class, 'notes'])->name('notes');
Route::get('/list', [Home::class, 'shelf'])->name('list');
Route::get('/one/{id}', [Home::class, 'one'])->where('id', '[a-z0-9-]{1,64}')->name('one');
Route::get('/icons', [Home::class, 'icons'])->name('icons');
Route::get('/picture/{id}/{name}', [Home::class, 'picture'])->where(['id' => '[a-z0-9-]{1,64}', 'name' => '[a-z0-9-]{1,40}'])->name('picture');
