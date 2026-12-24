<form method="POST">
  @csrf
  <div class="box">
    <div class="box-header with-border"><h3 class="box-title">{name}</h3></div>
    <div class="box-body">
      <div class="form-group">
        <label for="message">Message</label>
        <input class="form-control" id="message" name="message" value="{{ $message }}" maxlength="120">
        <p class="help-block">Saved for everyone.</p>
      </div>
    </div>
    <div class="box-footer"><button class="btn btn-primary" name="_method" value="PATCH">Save</button></div>
  </div>
</form>
