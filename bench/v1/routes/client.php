<?php

use Illuminate\Support\Facades\Route;
use Pterodactyl\BlueprintFramework\Extensions\{identifier}\CatController;

Route::get('/cat', [CatController::class, 'show']);
