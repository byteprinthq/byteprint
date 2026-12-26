<?php

namespace Byteprint\Admin;

use Illuminate\Console\Command;
use Pterodactyl\Services\Extensions\ExtensionRepository;

/** byp tells the page what it did. Only a person on the machine can run this, never the web. */
class NoteCommand extends Command
{
    private const int LIMIT = 65536;

    protected $signature = 'byteprint:note';

    protected $description = 'Take the notes of byp for the Byteprint page (reads JSON from its input).';

    public function handle(ExtensionRepository $extensions): int
    {
        $text = (string) stream_get_contents(STDIN, self::LIMIT + 1);
        $notes = strlen($text) > self::LIMIT ? null : json_decode($text, true);
        if (! is_array($notes)) {
            $this->error('These are no notes of byp.');

            return self::FAILURE;
        }

        // A doctor visit is kept until the next one; the rest is written new every time.
        foreach (['state', 'doctor', 'begun'] as $key) {
            if (is_array($notes[$key] ?? null)) {
                $extensions->settings('byteprint')->set($key, $notes[$key]);
            }
        }

        return self::SUCCESS;
    }
}
