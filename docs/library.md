# $byteprint, the library

`$byteprint` is there in every view and in every script of `Console.yml`. In a class, ask for it:

```php
use {runtime}\Library;

public function __construct(private Library $byteprint)
{
}
```

`$blueprint` is the same thing under its old name. In v1 there were three libraries, for the admin area, the client API and the
console. Here one has all of it.

## Values that stay

They are in the database, survive every update, and go when the extension is removed. A value is text, a number, true or
false, or a list.

| | |
|---|---|
| `dbGet($table, $record, $default = null)` | The value, or `$default` when there is none |
| `dbGetMany($table, $records = [], $default = null)` | A list from name to value. Without names: all of them |
| `dbSet($table, $record, $value)` | Saves one |
| `dbSetMany($table, ['a' => 1, 'b' => 2])` | Saves several |
| `dbSetSecret($table, $record, $value)` | Saves a password or token, encrypted. `dbGet` reads it. New, not in v1 |
| `dbForget($table, $record)` | Deletes one. Says whether it was there |
| `dbForgetMany($table, $records)` | Deletes several. Says whether any was there |
| `dbForgetAll($table)` | Deletes all of them |

`$table` is `'{identifier}'`. The name of another extension that is on reaches its values. Any other word is a drawer of its
own inside your extension: `dbSet('cache', 'a', 1)`.

For many entries of the same kind, such as notes or orders, make [a table](recipes.md#tables-and-first-data).

## Messages

| | |
|---|---|
| `alert($type, $message)` | A message on the extension's admin page. `$type` is `info`, `success`, `warning` or `danger` |
| `notify($text)` | The same as `alert('info', $text)` |
| `notifyNow($text)`, `notifyAfter($delay, $text)` | Do nothing. They did nothing in the last versions of v1 either and are here so that old code runs |
| `takeAlerts()` | Used by the admin page itself: gives the messages and empties the list |

## Other extensions

| | |
|---|---|
| `extension($identifier)` | Whether it is installed and on |
| `extensions()` | The names of all that are on |
| `extensionConfig($identifier)` | `['info' => ['name' => …, 'version' => …]]`, or `null`. The words are those of `conf.yml` |
| `extensionsConfigs()` | The same for all of them, as a collection |
| `extensionMetadata($identifier)` | Always `null`. In v1 it asked a server on the internet; Byteprint asks nobody |

## Files

| | |
|---|---|
| `importStylesheet($url)`, `importScript($url)` | A tag for a view: `{!! $byteprint->importScript('{webroot/public}/a.js') !!}`. After an update browsers load the new file |
| `fileRead($path)` | What is in it, or empty text |
| `fileMake($path)` | Makes an empty file |
| `fileWipe($path)` | **Deletes** a file or a whole folder. Says whether it worked |

What people may change belongs on a disk: `Storage::disk('{fs}')`, see [recipes](recipes.md#files-that-are-there-from-the-start).

## Tables

| | |
|---|---|
| `dropTables()` | Takes back the migrations of this extension, and only those. For [cleaning up on removal](recipes.md#cleaning-up-on-removal). New, not in v1 |
