<?php

use Illuminate\Support\Facades\Route;
use Pterodactyl\Services\Extensions\ExtensionRepository;

// GET /api/admin/extensions/byteprint/notes. The panel lets only root administrators in.
Route::get('/notes', fn (ExtensionRepository $extensions) => [
    'panel' => config('app.version'),
    'state' => $extensions->settings('byteprint')->get('state'),
    'doctor' => $extensions->settings('byteprint')->get('doctor'),
    // Extensions with pages of their own under Admin: they open from here.
    'pages' => $extensions->configuredEnabled()
        ->mapWithKeys(fn ($extension) => [$extension->id => collect($extension->screens)
            ->filter(fn (array $screen): bool => $screen['area'] === 'admin' && isset($screen['nav']) && ! str_contains($screen['path'], '$'))
            ->map(fn (array $screen): array => ['path' => $screen['path'], 'label' => $screen['nav']['label'] ?? $extension->name])
            ->values()->all()])
        ->filter()->all(),
])->name('notes');
