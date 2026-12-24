<?php

namespace Byteprint\Runtime\__NS__;

/** The panel settings of v1, for code that comes from there. Values are kept for this extension only. */
class Settings
{
    public function __construct(private readonly Library $library)
    {
    }

    public function get(string $key, mixed $default = null): mixed
    {
        return $this->library->dbGet(...[...$this->split($key), $default]);
    }

    public function set(string $key, mixed $value = null): void
    {
        $this->library->dbSet(...[...$this->split($key), $value]);
    }

    public function forget(string $key): void
    {
        $this->library->dbForget(...$this->split($key));
    }

    /** @return array{string, string} */
    private function split(string $key): array
    {
        return str_contains($key, '::') ? explode('::', $key, 2) : ['__ID__', $key];
    }
}
